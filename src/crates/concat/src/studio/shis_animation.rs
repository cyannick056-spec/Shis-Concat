// SPDX-License-Identifier: AGPL-3.0-or-later
//! Visual keypoint composer. The project is untouched until Apply.
use super::*;

const MAX_POINTS:usize=600;
const PROPS:[KeyProperty;5]=[KeyProperty::OffsetX,KeyProperty::OffsetY,KeyProperty::Scale,KeyProperty::Rotation,KeyProperty::Opacity];

#[derive(Clone)]
struct Snapshot { points:Vec<ShisAnimPoint>, phase:f32, focus:usize }
pub(super) struct AnimationSetup {
    id:String, original:Item, token:u64, image:slint::Image, loading:bool,
    aspect:f32,fit_w:f32,fit_h:f32, duration:f32, existing:bool,
    points:Vec<ShisAnimPoint>, focus:usize, phase:f32, status:String,
    clipboard:Vec<ShisAnimPoint>, recording:bool, base:ShisAnimPoint,
    undo:Vec<Snapshot>, redo:Vec<Snapshot>, gesture:bool,
    source_path:String, video:bool, preview_busy:bool, preview_phase:f32,
}
impl AnimationSetup{
    fn snapshot(&self)->Snapshot{Snapshot{points:self.points.clone(),phase:self.phase,focus:self.focus}}
    fn restore(&mut self,s:Snapshot){self.points=s.points;self.phase=s.phase;self.focus=s.focus;}
    fn remember(&mut self){if self.gesture{return;}let snap=self.snapshot();self.undo.push(snap);if self.undo.len()>48{self.undo.remove(0);}self.redo.clear();}
    fn step_history(&mut self,redo:bool){
        self.gesture=false;
        let snap=if redo{self.redo.pop()}else{self.undo.pop()};
        if let Some(s)=snap {let now=self.snapshot();if redo{self.undo.push(now);}else{self.redo.push(now);}self.restore(s);}
    }
}
fn clean(mut p:ShisAnimPoint)->ShisAnimPoint{
    let safe=|x:f32,lo:f32,hi:f32,fallback:f32|if x.is_finite(){x.clamp(lo,hi)}else{fallback};
    p.time=safe(p.time,0.,1.,0.);p.x=safe(p.x,-8.,8.,0.);p.y=safe(p.y,-8.,8.,0.);
    p.zoom=safe(p.zoom,0.05,16.,1.);p.rotation=safe(p.rotation,-180.,180.,0.);
    p.opacity=safe(p.opacity,0.,1.,1.);p.ease=p.ease.clamp(0,3);p
}
fn from_item(clip:&Item,time:f32)->ShisAnimPoint{
    let at=doc_view::content_at(clip,doc_view::tick(doc_view::start_s(clip)+f64::from(time)*doc_view::len_s(clip)));
    let v=|prop|doc_view::value_at(doc_view::animated(clip,prop),at) as f32;
    clean(ShisAnimPoint{time,x:v(KeyProperty::OffsetX),y:v(KeyProperty::OffsetY),zoom:v(KeyProperty::Scale),
        rotation:v(KeyProperty::Rotation),opacity:v(KeyProperty::Opacity),ease:0,selected:false})
}
fn control_points(i:i32)->[f64;4]{
    match i{1=>[0.42,0.,0.58,1.],2=>[0.42,0.,1.,1.],3=>[0.,0.,0.58,1.],_=>[0.,0.,1.,1.]}
}
fn eased(t:f32,mode:i32)->f32{
    if mode==0{return t;}
    let [x1,y1,x2,y2]=control_points(mode);
    let bez=|t:f64,a:f64,b:f64|3.*(1.-t)*(1.-t)*t*a+3.*(1.-t)*t*t*b+t*t*t;
    let (mut lo,mut hi)=(0.,1.);
    for _ in 0..15{let mid=(lo+hi)/2.;if bez(mid,x1,x2)<f64::from(t){lo=mid;}else{hi=mid;}}
    bez((lo+hi)/2.,y1,y2) as f32
}
fn sample(points:&[ShisAnimPoint],t:f32)->ShisAnimPoint{
    if points.is_empty(){return ShisAnimPoint{time:t,zoom:1.,opacity:1.,..Default::default()};}
    let n=points.partition_point(|p|p.time<t);
    let mut p=if n==0{points[0].clone()}else if n>=points.len(){points[points.len()-1].clone()}else{
        let a=&points[n-1];let b=&points[n];
        let k=eased(((t-a.time)/(b.time-a.time).max(0.00001)).clamp(0.,1.),b.ease);
        let lerp=|x:f32,y:f32|x+(y-x)*k;
        ShisAnimPoint{time:t,x:lerp(a.x,b.x),y:lerp(a.y,b.y),zoom:lerp(a.zoom,b.zoom),
            rotation:lerp(a.rotation,b.rotation),opacity:lerp(a.opacity,b.opacity),ease:b.ease,selected:false}
    };
    p.time=t;p.selected=false;p
}
fn normalise(s:&mut AnimationSetup,wanted:f32){
    s.points.sort_by(|a,b|a.time.total_cmp(&b.time));
    s.points.dedup_by(|a,b| (a.time-b.time).abs()<0.00001);
    s.focus=s.points.iter().enumerate().min_by(|(_,a),(_,b)|(a.time-wanted).abs().total_cmp(&(b.time-wanted).abs())).map_or(0,|(i,_)|i);
}
fn key_at(base:&ShisAnimPoint,t:f32,x:f32,y:f32,z:f32,r:f32,o:f32,e:i32)->ShisAnimPoint{
    clean(ShisAnimPoint{time:t,x:base.x+x,y:base.y+y,zoom:base.zoom*z,rotation:base.rotation+r,opacity:base.opacity*o,ease:e,selected:false})
}
fn preset(base:&ShisAnimPoint,id:i32)->Vec<ShisAnimPoint>{
    let k=|t,x,y,z,r,o,e|key_at(base,t,x,y,z,r,o,e);
    match id{
        0=>vec![k(0.,0.,0.,1.,0.,1.,0),k(1.,0.,0.,1.6,0.,1.,1)],
        1=>vec![k(0.,0.,0.,1.6,0.,1.,0),k(1.,0.,0.,1.,0.,1.,1)],
        2=>vec![k(0.,0.,0.,0.65,0.,0.,0),k(0.20,0.,0.,1.13,0.,1.,3),k(0.36,0.,0.,0.97,0.,1.,1),k(1.,0.,0.,1.,0.,1.,1)],
        3=>vec![k(0.,-0.65,0.,1.,0.,0.,0),k(0.30,0.025,0.,1.,0.,1.,3),k(0.45,0.,0.,1.,0.,1.,1),k(1.,0.,0.,1.,0.,1.,0)],
        4=>vec![k(0.,0.,0.,1.,0.,1.,0),k(0.25,0.,-0.055,1.,0.,1.,1),k(0.5,0.,0.,1.,0.,1.,1),k(0.75,0.,0.055,1.,0.,1.,1),k(1.,0.,0.,1.,0.,1.,1)],
        5=>vec![k(0.,0.,0.,1.,0.,0.,0),k(0.18,0.,0.,1.,0.,1.,1),k(0.82,0.,0.,1.,0.,1.,0),k(1.,0.,0.,1.,0.,0.,1)],
        6=>vec![k(0.,0.,0.,1.,0.,1.,0),k(0.10,0.,0.,1.22,0.,1.,3),k(0.30,0.,0.,1.,0.,1.,1),k(1.,0.,0.,1.,0.,1.,0)],
        7=>vec![k(0.,0.,0.,1.,-6.,1.,0),k(0.5,0.,0.,1.,6.,1.,1),k(1.,0.,0.,1.,-6.,1.,1)],
        _=>vec![k(0.,0.,0.,1.,0.,1.,0),k(1.,0.,0.,1.,0.,1.,1)],
    }
}

impl Studio {
    pub(crate) fn open_shis_animation(&mut self,id:Option<&str>){
        self.flush_commit();
        let Some(id)=id.map(str::to_owned).or_else(||self.sole_selection()) else{self.notify("Selecciona una imagen o video para animar.",true);return;};
        let Some(clip)=self.clip(&id).cloned() else{return;};
        if !matches!(self.kind(&clip),Kind::Image|Kind::Video)||self.clip_locked(&id,clip.lane){self.notify("Selecciona una imagen o video desbloqueado.",true);return;}
        let Some(media)=doc_view::media_of(self.committed(),&clip).cloned() else{return;};
        let (ow,oh)=self.output_size();
        let (ow,oh)=(f64::from(ow.max(1)),f64::from(oh.max(1)));
        let (sw,sh)=media.size.map_or((ow,oh),|s|(f64::from(s.width.get()),f64::from(s.height.get())));
        let (sw,sh)=clip.picture.crop.map_or((sw,sh),|r|(sw*(1.-r.left-r.right).max(0.1),sh*(1.-r.top-r.bottom).max(0.1)));
        let fit=(ow/sw).min(oh/sh);
        let duration=doc_view::len_s(&clip).max(0.02) as f32;
        let stretch_x=clip.picture.stretch_x.value;
        let stretch_y=clip.picture.stretch_y.value;
        let base=from_item(&clip,0.);
        let mut times=vec![0.];
        for prop in PROPS{
            for key in &doc_view::animated(&clip,prop).keys{
                let t=doc_view::share_of(&clip,key.at) as f32;
                if (0.0..=1.0).contains(&t){times.push(t);}
            }
        }
        let existing=PROPS.iter().any(|p|!doc_view::animated(&clip,*p).keys.is_empty());
        if existing{times.push(1.);}
        times.sort_by(f32::total_cmp);times.dedup_by(|a,b|(*a-*b).abs()<0.00001);
        let dense=times.len()>MAX_POINTS;
        if dense{let n=times.len();times=(0..MAX_POINTS).map(|i|times[i*(n-1)/(MAX_POINTS-1)]).collect();}
        let points=times.into_iter().map(|t|from_item(&clip,t)).collect();
        let video=self.kind(&clip)==Kind::Video;
        let source_at=if self.kind(&clip)==Kind::Image{0.}else{doc_view::source_second(&clip,doc_view::start_s(&clip)).max(0.)};
        let crop=clip.picture.crop;let flip_h=clip.picture.flip_h;let flip_v=clip.picture.flip_v;
        self.pause();self.end_audition();self.cancel_colour_pick();self.selection=vec![id.clone()];
        self.shis_dialog_token=self.shis_dialog_token.wrapping_add(1);let token=self.shis_dialog_token;
        self.shis_animation=Some(AnimationSetup{id,original:clip,token,image:slint::Image::default(),loading:true,
            aspect:(ow/oh) as f32,fit_w:(sw*fit/ow*stretch_x) as f32,fit_h:(sh*fit/oh*stretch_y) as f32,duration,existing,
            points,focus:0,phase:0.,clipboard:vec![],recording:false,base,undo:vec![],redo:vec![],gesture:false,source_path:media.path.clone(),video,preview_busy:false,preview_phase:0.,
            status:if dense{"Hay muchas claves; la vista las muestra muestreadas. Simplifica primero si quieres conservar la trayectoria.".into()}else{"Mueve el cabezal y arrastra la imagen o cambia el zoom: se crea un punto automáticamente. No se modifica el proyecto hasta Aplicar.".into()},
        });
        let path=media.path;
        spawn_in_project(move||{
            let frame=media::card_still(&path,source_at,960).map_err(|e|e.to_string())?;
            let (w,h)=(frame.width(),frame.height());
            let raw=image::RgbaImage::from_raw(w,h,frame.pixels().to_vec()).ok_or("Formato de vista no compatible.")?;
            let mut img=if let Some(r)=crop{
                let x=((r.left*f64::from(w)).round() as u32).min(w-1);
                let y=((r.top*f64::from(h)).round() as u32).min(h-1);
                let cw=((1.-r.left-r.right).max(0.1)*f64::from(w)).round() as u32;
                let ch=((1.-r.top-r.bottom).max(0.1)*f64::from(h)).round() as u32;
                image::imageops::crop_imm(&raw,x,y,cw.clamp(1,w-x),ch.clamp(1,h-y)).to_image()
            }else{raw};
            if flip_h{image::imageops::flip_horizontal_in_place(&mut img);}
            if flip_v{image::imageops::flip_vertical_in_place(&mut img);}
            Frame::from_rgba(img.width(),img.height(),img.into_raw()).ok_or("No se pudo preparar la vista.").map_err(str::to_owned)
        },move|studio,_,_,out|{
            if let Some(s)=studio.shis_animation.as_mut().filter(|s|s.token==token){
                s.loading=false;
                if let Ok(frame)=out{s.image=image_of(&frame);}else{s.status="No se pudo cargar la imagen de referencia; los controles siguen disponibles.".into();}
            }
        });
    }
    /// A single sampled source-frame job at a time; unlike the main
    /// compositor this preview deliberately excludes other tracks and effects.
    pub(crate) fn shis_animation_preview(&mut self,phase:f32){
        let Some(s)=self.shis_animation.as_mut() else{return;};
        if !s.video||s.loading||s.preview_busy||!phase.is_finite(){return;}
        let phase=phase.clamp(0.,1.);
        if (phase-s.preview_phase).abs()*s.duration<0.12{return;}
        s.preview_busy=true;s.preview_phase=phase;
        let token=s.token;let path=s.source_path.clone();let clip=s.original.clone();
        let t=doc_view::start_s(&clip)+(f64::from(phase)*doc_view::len_s(&clip)).min((doc_view::len_s(&clip)-0.03).max(0.));
        let source_at=doc_view::source_second(&clip,t).max(0.);
        let crop=clip.picture.crop;let flip_h=clip.picture.flip_h;let flip_v=clip.picture.flip_v;
        spawn_in_project(move||{
            let frame=media::card_still(&path,source_at,720).map_err(|e|e.to_string())?;
            let (w,h)=(frame.width(),frame.height());
            let raw=image::RgbaImage::from_raw(w,h,frame.pixels().to_vec()).ok_or("Formato de vista no compatible.")?;
            let mut img=if let Some(r)=crop{
                let x=((r.left*f64::from(w)).round() as u32).min(w-1);
                let y=((r.top*f64::from(h)).round() as u32).min(h-1);
                let cw=((1.-r.left-r.right).max(0.1)*f64::from(w)).round() as u32;
                let ch=((1.-r.top-r.bottom).max(0.1)*f64::from(h)).round() as u32;
                image::imageops::crop_imm(&raw,x,y,cw.clamp(1,w-x),ch.clamp(1,h-y)).to_image()
            }else{raw};
            if flip_h{image::imageops::flip_horizontal_in_place(&mut img);}
            if flip_v{image::imageops::flip_vertical_in_place(&mut img);}
            Frame::from_rgba(img.width(),img.height(),img.into_raw()).ok_or("No se pudo preparar la vista.").map_err(str::to_owned)
        },move|studio,_,_,out|{
            if let Some(s)=studio.shis_animation.as_mut().filter(|s|s.token==token){
                s.preview_busy=false;if let Ok(frame)=out{s.image=image_of(&frame);}
            }
        });
    }
    pub(crate) fn publish_shis_animation(&self,app:&App){
        let editor=app.global::<Editor>();
        let Some(s)=&self.shis_animation else{editor.set_shis_animation_data(ShisAnimData::default());return;};
        let trajectory=s.points.iter().enumerate().map(|(i,p)|format!("{} {:.4} {:.4}",if i==0{"M"}else{"L"},0.5+p.x,0.5+p.y)).collect::<Vec<_>>().join(" ");
        let presets=self.prefs.shis_animation_presets.keys().map(|n|SharedString::from(n.as_str())).collect::<Vec<_>>();
        editor.set_shis_animation_data(ShisAnimData{open:true,name:s.original.name.as_str().into(),status:s.status.as_str().into(),
            duration:s.duration,aspect:s.aspect,fit_w:s.fit_w,fit_h:s.fit_h,image:s.image.clone(),loading:s.loading,existing:s.existing,
            trajectory:trajectory.into(),points:ModelRc::new(VecModel::from(s.points.clone())),focused:s.focus as i32,presets:ModelRc::new(VecModel::from(presets)),recording:s.recording});
        editor.set_shis_animation_current(sample(&s.points,s.phase));
    }
    pub(crate) fn shis_animation_scrub(&mut self,app:&App,time:f32){
        let Some(s)=self.shis_animation.as_mut() else{return;};
        if !time.is_finite(){return;}s.phase=time.clamp(0.,1.);
        app.global::<Editor>().set_shis_animation_current(sample(&s.points,s.phase));
    }
    pub(crate) fn shis_animation_record(&mut self,app:&App,time:f32,x:f32,y:f32){
        let Some(s)=self.shis_animation.as_mut() else{return;};
        if !s.recording||!time.is_finite(){return;}
        let mut p=s.base.clone();p.time=time.clamp(0.,1.);p.x=x;p.y=y;p.ease=0;p.selected=false;p=clean(p);
        if s.points.len()<MAX_POINTS{
            if s.points.last().is_some_and(|last|(last.time-p.time).abs()<0.00001){if let Some(last)=s.points.last_mut(){*last=p.clone();}}
            else{s.points.push(p.clone());}
        }
        s.phase=p.time;app.global::<Editor>().set_shis_animation_current(p);
    }
    pub(crate) fn shis_animation_change(&mut self,point:ShisAnimPoint){
        if let Some(s)=self.shis_animation.as_mut(){
            if s.recording||s.points.is_empty(){return;}
            s.remember();let mut point=clean(point);point.selected=s.points[s.focus].selected;
            s.points[s.focus]=point.clone();s.phase=point.time;normalise(s,point.time);
        }
    }
    pub(crate) fn shis_animation_upsert(&mut self,point:ShisAnimPoint){
        let Some(s)=self.shis_animation.as_mut() else{return;};
        if s.recording{return;}
        let mut p=clean(point);let t=p.time;
        let epsilon=(0.007/s.duration.max(0.02)).max(0.00001);
        let existing=s.points.iter().position(|old|(old.time-t).abs()<=epsilon);
        if existing.is_none()&&s.points.len()>=MAX_POINTS{s.status="Límite de puntos alcanzado.".into();return;}
        s.remember();
        if let Some(i)=existing{p.time=s.points[i].time;p.selected=s.points[i].selected;s.points[i]=p;}else{p.selected=false;s.points.push(p);}
        s.phase=t;normalise(s,t);
    }
    pub(crate) fn shis_animation_action(&mut self,action:&str,index:i32,value:f32,text:&str){
        if action=="close"{self.shis_animation=None;return;}
        if action=="apply"{self.apply_shis_animation(value>0.5);return;}
        let Some(s)=self.shis_animation.as_mut() else{return;};
        let i=index.max(0) as usize;
        match action{
            "undo"|"redo"=>{if !s.recording{s.step_history(action=="redo");}}
            "gesture-start"=>{if !s.recording&&!s.gesture{s.remember();s.gesture=true;}}
            "gesture-end"=>{s.gesture=false;}
            "preset"=>{s.remember();s.points=preset(&s.base,index);s.focus=0;s.phase=0.;s.status="Preset listo: modifica los puntos como quieras.".into();}
            "focus"=>{if i<s.points.len(){s.focus=i;s.phase=s.points[i].time;}}
            "previous"|"next"=>{let t=value.clamp(0.,1.);let i=if action=="previous"{s.points.iter().rposition(|p|p.time<t-0.00001).unwrap_or(0)}else{s.points.iter().position(|p|p.time>t+0.00001).unwrap_or(s.points.len()-1)};s.focus=i;s.phase=s.points[i].time;}
            "remove-here"=>{if s.points.len()>1{if let Some(i)=s.points.iter().position(|p|(p.time-value).abs()<0.007/s.duration.max(0.02)){s.remember();s.points.remove(i);normalise(s,value);s.phase=value.clamp(0.,1.);}}}
            "toggle"=>{if let Some(p)=s.points.get_mut(i){p.selected=!p.selected;}}
            "add"=>{if value.is_finite(){let t=value.clamp(0.,1.);if let Some(i)=s.points.iter().position(|p|(p.time-t).abs()<0.00001){s.focus=i;s.phase=t;}else if s.points.len()<MAX_POINTS{s.remember();let mut p=sample(&s.points,t);p.selected=false;s.points.push(p);normalise(s,t);s.phase=t;}}}
            "remove"=>{if s.points.len()>1&&i<s.points.len(){s.remember();s.points.remove(i);{let wanted=s.phase;normalise(s,wanted);};}}
            "delete-selected"=>{let n=s.points.iter().filter(|p|!p.selected).count();if n>=1{s.remember();s.points.retain(|p|!p.selected);{let wanted=s.phase;normalise(s,wanted);};}else{s.status="Conserva al menos un punto.".into();}}
            "copy"=>{s.clipboard=s.points.iter().filter(|p|p.selected).cloned().collect();if s.clipboard.is_empty(){if let Some(p)=s.points.get(s.focus){s.clipboard.push(p.clone());}}s.status=format!("{} puntos copiados.",s.clipboard.len());}
            "paste"=>{if let Some(first)=s.clipboard.first(){let shift=value-first.time;let copied:Vec<_>=s.clipboard.iter().cloned().map(|mut p|{p.time=(p.time+shift).clamp(0.,1.);p.selected=true;p}).collect();s.remember();for p in copied{if let Some(i)=s.points.iter().position(|q|(q.time-p.time).abs()<0.00001){s.points[i]=p;}else if s.points.len()<MAX_POINTS{s.points.push(p);}}normalise(s,value);s.phase=value.clamp(0.,1.);}}
            "shift"=>{if value.is_finite(){s.remember();let any=s.points.iter().any(|p|p.selected);for (i,p) in s.points.iter_mut().enumerate(){if p.selected||!any&&i==s.focus{p.time=(p.time+value).clamp(0.,1.);}}{let wanted=s.phase+value;normalise(s,wanted);};}}
            "record-start"=>{s.remember();s.points.clear();s.recording=true;s.phase=0.;s.status="Grabando posición: arrastra el centro en la vista.".into();}
            "record-stop"=>{s.recording=false;if s.points.is_empty(){s.points=preset(&s.base,-1);}else if s.points.len()==1{let mut p=s.points[0].clone();p.time=1.;s.points.push(p);}{let wanted=s.phase;normalise(s,wanted);};s.status="Grabación lista. Puedes ajustar los puntos o aplicar.".into();}
            "save-preset"=>{let name=text.trim().chars().take(64).collect::<String>();if !name.is_empty()&&s.points.len()>=2{
                self.prefs.shis_animation_presets.insert(name.clone(),s.points.iter().map(|p|[p.time,p.x,p.y,p.zoom,p.rotation,p.opacity,p.ease as f32]).collect());
                self.prefs.save(&self.host.dirs);s.status=format!("Preset guardado: {name}");
            }}
            "load-preset"=>{if let Some(saved)=self.prefs.shis_animation_presets.get(text){let points:Vec<_>=saved.iter().take(MAX_POINTS).map(|a|clean(ShisAnimPoint{time:a[0],x:a[1],y:a[2],zoom:a[3],rotation:a[4],opacity:a[5],ease:a[6] as i32,selected:false})).collect();if points.len()>=2{s.remember();s.points=points;normalise(s,0.);s.phase=0.;}}}
            _=>{}
        }
    }
    fn apply_shis_animation(&mut self,replace:bool){
        let Some(s)=self.shis_animation.as_ref() else{return;};
        if s.recording||s.points.len()<2{return;}
        if s.existing&&!replace{if let Some(s)=self.shis_animation.as_mut(){s.status="Confirma el reemplazo de las claves actuales.".into();}return;}
        if self.clip(&s.id)!=Some(&s.original)||self.clip_locked(&s.id,s.original.lane){if let Some(s)=self.shis_animation.as_mut(){s.status="El material cambió o está bloqueado. Abre la ventana de nuevo.".into();}return;}
        let Some(item)=doc_view::parse::<ItemId>(&s.id) else{return;};
        let id=s.id.clone();let original=s.original.clone();let start=doc_view::start_s(&original);
        let mut commands=Vec::new();
        for prop in PROPS{if !doc_view::animated(&original,prop).keys.is_empty(){commands.push(Command::ClearClipKeys{item,property:prop});}}
        for p in &s.points{
            let at=doc_view::content_at(&original,doc_view::tick(start+doc_view::len_s(&original)*f64::from(p.time)));
            let ease=if p.ease==0{model::Ease::LINEAR}else{doc_view::ease_of(control_points(p.ease))};
            for (property,value) in PROPS.into_iter().zip([p.x,p.y,p.zoom,p.rotation,p.opacity]){
                commands.push(Command::SetClipKey{item,property,at,value:f64::from(value),ease:ease.clone()});
            }
        }
        self.apply(Command::Batch{commands});
        if self.clip(&id).is_some_and(|clip|!clip.picture.scale.keys.is_empty()){
            self.shis_animation=None;self.selection=vec![id];self.seek(start as f32);self.notify("Animación aplicada. Los puntos se pueden editar o deshacer con Ctrl+Z.",false);
        }else{self.notify("No se pudieron guardar los fotogramas clave.",true);}
    }
    /// Remove only redundant LINEAR position keys, preserving endpoints and any authored easing.
    pub(crate) fn shis_simplify_tracking_keys(&mut self,tolerance:f32){
        let Some(id)=self.sole_selection() else{self.notify("Selecciona un clip con seguimiento.",true);return;};
        let Some(original)=self.clip(&id).cloned() else{return;};
        if self.clip_locked(&id,original.lane){return;}
        let Some(item)=doc_view::parse::<ItemId>(&id) else{return;};
        let (w,h)=self.output_size();
        let mut commands=Vec::new();
        for (prop,dimension) in [(KeyProperty::OffsetX,f64::from(w.max(1))),(KeyProperty::OffsetY,f64::from(h.max(1)))]{
            let keys=&doc_view::animated(&original,prop).keys;
            if keys.len()<3{continue;}
            let linear=|e:&model::Ease|{let [x1,y1,x2,y2]=doc_view::ease_parts(e);(x1-y1).abs()<1e-8&&(x2-y2).abs()<1e-8};
            let mut keep=vec![false;keys.len()];keep[0]=true;keep[keys.len()-1]=true;
            for i in 1..keys.len(){if !linear(&keys[i].ease){keep[i]=true;keep[i-1]=true;}}
            let anchors:Vec<_>=keep.iter().enumerate().filter_map(|(i,k)|k.then_some(i)).collect();
            let mut stack:Vec<_>=anchors.windows(2).map(|p|(p[0],p[1])).collect();
            let tol=f64::from(tolerance.clamp(0.1,15.))/dimension;
            while let Some((a,b))=stack.pop(){
                if b<=a+1{continue;}
                let t0=doc_view::share_of(&original,keys[a].at);let t1=doc_view::share_of(&original,keys[b].at);
                let mut best=(0.,a);
                for i in a+1..b{
                    let t=doc_view::share_of(&original,keys[i].at);
                    let z=keys[a].value+(keys[b].value-keys[a].value)*((t-t0)/(t1-t0).max(1e-12));
                    let err=(keys[i].value-z).abs();if err>best.0{best=(err,i);}
                }
                if best.0>tol{keep[best.1]=true;stack.push((a,best.1));stack.push((best.1,b));}
            }
            for (i,key) in keys.iter().enumerate(){if !keep[i]{commands.push(Command::ClearClipKey{item,property:prop,at:key.at});}}
        }
        let n=commands.len();if n>0{self.apply(Command::Batch{commands});self.notify(&format!("Se eliminaron {n} claves redundantes (Ctrl+Z para deshacer)."),false);}
        else{self.notify("No se encontraron claves redundantes dentro de esa tolerancia.",false);}
    }
}
use concat_core::frame::Frame;

#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn sampled_motion_has_correct_endpoints(){
        let base=ShisAnimPoint{zoom:1.,opacity:1.,..Default::default()};
        let points=preset(&base,0);assert!((sample(&points,0.).zoom-1.).abs()<1e-5);assert!((sample(&points,1.).zoom-1.6).abs()<1e-5);
        assert!((sample(&points,0.5).zoom-1.3).abs()<1e-3);
    }
}
