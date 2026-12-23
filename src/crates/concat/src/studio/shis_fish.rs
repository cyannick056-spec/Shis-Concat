// SPDX-License-Identifier: AGPL-3.0-or-later
//! Optional Fish Audio client. The API key is only in memory and curl's stdin;
//! no credentials or narration text are placed in process arguments or logs.
use super::*;
use std::{io::Write, path::PathBuf, process::{Command as Process,Stdio}};

pub(super) struct FishSetup{
    token:u64,busy:bool,status:String,voices:Vec<(String,String,String)>,
    generated:Option<PathBuf>,landing:f64,
}
fn voice_id(input:&str)->Option<String>{
    let s=input.trim();
    let s=s.strip_prefix("https://fish.audio/m/").or_else(||s.strip_prefix("https://fish.audio/voice/")).unwrap_or(s);
    let id=s.split(['?','#','/']).next()?;
    (!id.is_empty() && id.len()<=80 && id.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'||b==b'_')).then(||id.to_owned())
}
fn urlencode(s:&str)->String{
    let mut out=String::new();
    for b in s.bytes(){if b.is_ascii_alphanumeric()||b"-_.~".contains(&b){out.push(char::from(b));}else{out.push_str(&format!("%{b:02X}"));}}
    out
}
fn valid_key(key:&str)->bool{!key.is_empty()&&key.len()<=512&&key.bytes().all(|b|b.is_ascii_graphic()&&b!=b'"'&&b!=b'\\')}
fn quoted(s:&str)->String{serde_json::to_string(s).unwrap_or_else(|_|"\"\"".into())}
/// No shell; only the pinned Fish HTTPS host. The key and body travel in an
/// ephemeral curl config over stdin; redirects are not followed.
fn request(key:&str,url:&str,model:Option<&str>,body:Option<&str>)->Result<Vec<u8>,String>{
    if !url.starts_with("https://api.fish.audio/"){return Err("URL no admitida.".into());}
    if !key.is_empty()&&!valid_key(key){return Err("La clave API no es válida.".into());}
    let mut config=format!("url = {}\n",quoted(url));
    if !key.is_empty(){config.push_str(&format!("header = {}\n",quoted(&format!("Authorization: Bearer {key}"))));}
    if let Some(model)=model{
        config.push_str(&format!("header = {}\n",quoted(&format!("model: {model}"))));
    }
    if let Some(body)=body{
        config.push_str("request = \"POST\"\nheader = \"Content-Type: application/json\"\n");
        config.push_str(&format!("data-binary = {}\n",quoted(body)));
    }
    let mut command=Process::new(if cfg!(windows){"curl.exe"}else{"curl"});
    #[cfg(windows)] {use std::os::windows::process::CommandExt;command.creation_flags(0x08000000);}
    command.args(["-q","--silent","--show-error","--fail","--proto","=https","--connect-timeout","10","--max-time","90","--max-filesize","33554432","--config","-"])
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child=command.spawn().map_err(|_|"No se encontró curl o no pudo abrirse. Usa la web de Fish Audio.".to_owned())?;
    if let Some(mut stdin)=child.stdin.take(){if stdin.write_all(config.as_bytes()).is_err(){let _=child.kill();let _=child.wait();return Err("No se pudo preparar la conexión a Fish Audio.".into());}}
    let out=child.wait_with_output().map_err(|_|"No se pudo completar la conexión.".to_owned())?;
    if !out.status.success(){
        // curl's fixed status number is sufficient; never expose its output,
        // which might echo remote content or the request.
        let err=String::from_utf8_lossy(&out.stderr);
        let code=["401","402","403","404","429","400","422","500","503"].iter().find(|c|err.contains(**c));
        return Err(match code.copied(){
            Some("401")=>"Clave API incorrecta o no autorizada.".into(),
            Some("402")=>"Revisa el crédito de API o el modelo disponible en tu cuenta.".into(),
            Some("403")=>"Tu cuenta no tiene permiso para esta voz o modelo.".into(),
            Some("404")=>"No se encontró la voz o el modelo.".into(),
            Some("429")=>"Límite de solicitudes alcanzado. Espera antes de volver a intentar.".into(),
            Some("400")|Some("422")=>"Fish Audio rechazó los parámetros. Revisa la voz y el texto.".into(),
            _=>"Fish Audio no respondió correctamente. Revisa internet, la disponibilidad del servicio y tu cuenta.".into(),
        });
    }
    if out.stdout.is_empty()||out.stdout.len()>32*1024*1024{return Err("La respuesta está vacía o es demasiado grande.".into());}
    Ok(out.stdout)
}
fn search(key:&str,query:&str)->Result<Vec<(String,String,String)>,String>{
    let url=format!("https://api.fish.audio/model?page_size=24&page_number=1&title={}",urlencode(query));
    let data=request(key,&url,None,None)?;
    let json:serde_json::Value=serde_json::from_slice(&data).map_err(|_|"Respuesta de catálogo no válida.".to_owned())?;
    let items=json.get("items").and_then(|v|v.as_array()).ok_or("No se encontró el catálogo de voces.")?;
    Ok(items.iter().filter_map(|v|{
        let id=voice_id(v.get("_id").or_else(||v.get("id"))?.as_str()?)?;
        let name=v.get("title").and_then(|a|a.as_str()).unwrap_or("Voz").chars().take(90).collect::<String>();
        let detail=v.get("description").and_then(|a|a.as_str()).unwrap_or("").chars().take(180).collect::<String>();
        Some((id,name,detail))
    }).collect())
}
fn generate(key:&str,id:&str,text:&str,paid:bool,speed:f32,folder:PathBuf)->Result<PathBuf,String>{
    let body=serde_json::json!({"text":text,"reference_id":id,"format":"mp3","mp3_bitrate":192,
        "latency":"balanced","prosody":{"speed":speed.clamp(0.5,2.)}});
    let model=if paid{"s3-pro"}else{"s3-pro-free"};
    let bytes=request(key,"https://api.fish.audio/v1/tts",Some(model),Some(&body.to_string()))?;
    // MP3 starts with an ID3 tag or an MPEG sync word. Do not write an API
    // error body as a sound file, even if the server gives it status 200.
    if !bytes.starts_with(b"ID3") && !(bytes.len()>2&&bytes[0]==0xff&&bytes[1]&0xe0==0xe0){return Err("Fish Audio devolvió un formato distinto de MP3.".into());}
    std::fs::create_dir_all(&folder).map_err(|_|"No se pudo crear la carpeta de audio del proyecto.".to_owned())?;
    let unique=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    let path=folder.join(format!("Fish-Audio-{unique}.mp3"));
    let mut file=std::fs::OpenOptions::new().write(true).create_new(true).open(&path).map_err(|_|"No se pudo guardar el audio.".to_owned())?;
    file.write_all(&bytes).map_err(|_|"No se pudo escribir el audio completo.".to_owned())?;
    Ok(path)
}

impl Studio{
    pub(crate) fn open_shis_fish(&mut self){
        if self.session.is_none(){self.notify("Abre un proyecto primero.",true);return;}
        if self.shis_fish.as_ref().is_some_and(|s|s.busy){return;}
        self.pause();self.end_audition();self.shis_dialog_token=self.shis_dialog_token.wrapping_add(1);
        self.shis_fish=Some(FishSetup{token:self.shis_dialog_token,busy:false,status:"Busca voces o pega el enlace de una voz. Usa tu propia clave API.".into(),voices:vec![],generated:None,landing:f64::from(self.playhead)});
    }
    pub(crate) fn publish_shis_fish(&self,app:&App){
        let editor=app.global::<Editor>();
        let Some(s)=&self.shis_fish else{editor.set_shis_fish_data(ShisFishData::default());return;};
        let voice=|id:&str,name:&str,detail:&str|ShisFishVoice{id:id.into(),name:name.into(),detail:detail.into(),favourite:self.prefs.shis_fish_favourites.contains_key(id)};
        let voices=s.voices.iter().map(|(id,name,detail)|voice(id,name,detail)).collect::<Vec<_>>();
        let favs=self.prefs.shis_fish_favourites.iter().map(|(id,name)|voice(id,name,"")).collect::<Vec<_>>();
        editor.set_shis_fish_data(ShisFishData{open:true,busy:s.busy,status:s.status.as_str().into(),voices:ModelRc::new(VecModel::from(voices)),
            path:s.generated.as_ref().map_or_else(SharedString::default,|p|SharedString::from(p.to_string_lossy().as_ref())),
            favourite_list:ModelRc::new(VecModel::from(favs))});
    }
    pub(crate) fn shis_fish_search(&mut self,key:String,query:String){
        let Some(s)=self.shis_fish.as_mut() else{return;};if s.busy{return;}
        let key=key.trim().to_owned();let query=query.trim().chars().take(120).collect::<String>();
        if !key.is_empty()&&!valid_key(&key){s.status="Introduce una clave API válida.".into();return;}
        s.busy=true;s.status="Buscando voces…".into();let token=s.token;
        spawn_in_project(move||search(&key,&query),move|studio,_,_,out|{
            if let Some(s)=studio.shis_fish.as_mut().filter(|s|s.token==token){s.busy=false;match out{
                Ok(voices)=>{s.status=format!("{} voces encontradas. Selecciona una o abre su página para escuchar una muestra.",voices.len());s.voices=voices;}
                Err(e)=>s.status=format!("No se pudieron buscar voces: {e}"),
            }}
        });
    }
    pub(crate) fn shis_fish_generate(&mut self,key:String,voice:String,text:String,paid:bool,speed:f32){
        let Some(project)=self.session.as_ref().map(|p|p.path().to_owned()) else{return;};
        let Some(s)=self.shis_fish.as_mut() else{return;};if s.busy{return;}
        let key=key.trim().to_owned();
        if !valid_key(&key){s.status="Pega tu clave API de Fish Audio primero.".into();return;}
        let Some(id)=voice_id(&voice) else{s.status="Elige una voz o pega su enlace / ID.".into();return;};
        if text.trim().is_empty()||text.chars().count()>3000||!speed.is_finite(){s.status="Escribe entre 1 y 3000 caracteres.".into();return;}
        let folder=PathBuf::from(project).join("generated").join("fish-audio");
        let token=s.token;s.busy=true;s.status="Generando la voz. Espera a que termine; no se harán reintentos automáticos.".into();
        s.landing=f64::from(self.playhead);
        spawn_long_in_project(move||generate(&key,&id,&text,paid,speed,folder),move|studio,_,_,out|{
            if let Some(s)=studio.shis_fish.as_mut().filter(|s|s.token==token){s.busy=false;match out{
                Ok(path)=>{s.generated=Some(path);s.status="Audio generado. Escúchalo o insértalo en la línea de tiempo.".into();}
                Err(e)=>s.status=format!("No se pudo generar el audio: {e}"),
            }}
        });
    }
    pub(crate) fn shis_fish_action(&mut self,action:&str,id:&str,name:&str){
        if action=="web"{let _=opener::open("https://fish.audio/");return;}
        if action=="api"{let _=opener::open("https://fish.audio/developers/");return;}
        if action=="voice"{if let Some(id)=voice_id(id){let _=opener::open(format!("https://fish.audio/m/{id}/"));}return;}
        let Some(s)=self.shis_fish.as_mut() else{return;};if s.busy{return;}
        match action{
            "close"=>self.shis_fish=None,
            "favourite"=>{if let Some(id)=voice_id(id){
                if self.prefs.shis_fish_favourites.contains_key(&id){self.prefs.shis_fish_favourites.remove(&id);}
                else{self.prefs.shis_fish_favourites.insert(id,name.chars().take(90).collect());}
                self.prefs.save(&self.host.dirs);
            }}
            "listen"=>{if let Some(path)=&s.generated{if opener::open(path).is_err(){s.status="No se pudo abrir el reproductor de audio.".into();}}}
            "insert"=>{
                let Some(path)=s.generated.clone() else{return;};
                let token=s.token;let landing=s.landing;s.busy=true;s.status="Importando el audio…".into();
                spawn_in_project(move||media::probe(path.to_string_lossy().as_ref()),move|studio,_,_,out|{
                    if studio.shis_fish.as_ref().is_none_or(|s|s.token!=token){return;}
                    match out{
                        Ok(summary)=>{
                            let mut media=summary.to_new_media();media.origin=Some(model::MediaOrigin::Speech);
                            let added=studio.apply(Command::AddMedia{media});
                            let media_id=added.and_then(|id|id.typed::<MediaId>()).or_else(||doc_view::media_at_path(studio.committed(),&summary.path).map(|(id,_)|id));
                            if let Some(media)=media_id{
                                if let Some(item)=studio.apply(Command::AddClipAtFirstFree{media,start:doc_view::tick(landing)}).and_then(|id|id.typed::<ItemId>()){
                                    studio.selection=vec![item.to_string()];studio.seek(landing as f32);
                                    studio.shis_fish=None;studio.notify("Voz de Fish Audio añadida a la línea de tiempo.",false);return;
                                }
                            }
                            if let Some(s)=studio.shis_fish.as_mut(){s.busy=false;s.status="El archivo quedó disponible en Medios; no se pudo colocarlo automáticamente.".into();}
                        }
                        Err(e)=>{if let Some(s)=studio.shis_fish.as_mut(){s.busy=false;s.status=format!("No se pudo importar: {e}");}}
                    }
                });
            }
            _=>{}
        }
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn ids_and_queries_are_safe(){
        assert_eq!(voice_id("https://fish.audio/m/abc123/?foo=1").as_deref(),Some("abc123"));
        assert!(voice_id("https://evil.example/").is_none());
        assert_eq!(urlencode("niña & voz"),"ni%C3%B1a%20%26%20voz");
    }
}
