// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shis' user-owned toolbar and portable clip attributes.
use super::*;
use crate::prefs::{ShisAttributePreset, ShisEffectPreset};

type Tool = (&'static str, &'static str, &'static str, Glyph, i32);
const TOOLS: &[Tool] = &[
    ("add-track", "Agregar pista", "Abre las opciones para crear una pista encima o debajo.", Glyph::Plus, 0),
    ("add-track-top", "Pista arriba", "Crea una pista nueva sobre las existentes.", Glyph::Plus, 0),
    ("add-track-bottom", "Pista debajo", "Crea una pista nueva debajo de las existentes.", Glyph::Rows, 0),
    ("undo", "Deshacer", "Vuelve a la edición anterior y muestra su lugar en el tiempo.", Glyph::Undo, 1),
    ("redo", "Rehacer", "Recupera la edición deshecha y muestra dónde ocurrió.", Glyph::Redo, 1),
    ("split", "Dividir en el cabezal", "Corta el clip en la posición del cursor de reproducción.", Glyph::Split, 2),
    ("razor", "Cuchilla", "Activa la división de clips con el mouse.", Glyph::Razor, 2),
    ("merge", "Unir clips", "Combina los clips seleccionados en uno.", Glyph::Merge, 3),
    ("delete-left", "Eliminar izquierda", "Recorta la parte anterior al cabezal.", Glyph::DeleteLeft, 2),
    ("delete-right", "Eliminar derecha", "Recorta la parte posterior al cabezal.", Glyph::DeleteRight, 2),
    ("delete", "Eliminar", "Elimina los materiales seleccionados.", Glyph::Trash, 4),
    ("ripple-delete", "Eliminar y cerrar hueco", "Elimina y desplaza lo que queda para cerrar el espacio.", Glyph::Fold, 3),
    ("verbs", "Transformaciones rápidas", "Abre congelar, invertir, reflejar y rotar.", Glyph::MirrorRotate, 5),
    ("freeze", "Congelar fotograma", "Crea una imagen fija en el punto del cabezal.", Glyph::Frame, 5),
    ("reverse", "Reproducir al revés", "Invierte la reproducción del clip seleccionado.", Glyph::Reverse, 5),
    ("mirror", "Reflejar horizontalmente", "Voltea la imagen de izquierda a derecha.", Glyph::FlipH, 5),
    ("rotate", "Rotar", "Gira la imagen seleccionada un cuarto de vuelta.", Glyph::Rotate, 5),
    ("crop", "Recorte visual", "Recorta los bordes del material sin estirarlo.", Glyph::Crop, 5),
    ("pan", "Herramienta mano", "Desplaza la vista de la línea sin mover clips.", Glyph::Hand, 1),
    ("trim-follow", "Seguir durante recorte", "El visor sigue el borde mientras ajustas la duración.", Glyph::TrimFollow, 2),
    ("snap", "Imán de clips", "Alinea bordes de clips con los puntos cercanos.", Glyph::Magnet, 3),
    ("playhead-snap", "Ajuste del cabezal", "Fija el cabezal a fotogramas y puntos cercanos.", Glyph::SnapPlayhead, 6),
    ("magnetic", "Línea magnética", "Cierra huecos al eliminar o recortar.", Glyph::Fold, 3),
    ("linkage", "Vinculación", "Mantiene las pistas relacionadas al editar.", Glyph::Link, 3),
    ("captions", "Subtítulos", "Abre la generación y configuración de subtítulos.", Glyph::TextMark, 7),
    ("speak", "Texto a voz", "Abre el panel de texto a voz.", Glyph::Volume, 6),
    ("voiceover", "Grabar voz", "Graba narración sobre la línea de tiempo.", Glyph::Mic, 6),
    ("axis", "Visor al pasar el mouse", "Muestra el fotograma bajo el puntero en la línea.", Glyph::Axis, 6),
    ("axis-options", "Opciones del visor", "Elige si la vista al pasar el mouse incluye sonido.", Glyph::ChevronDown, 6),
    ("fit", "Ajustar línea al ancho", "Muestra toda la duración del proyecto.", Glyph::Fit, 1),
    ("zoom-out", "Alejar línea", "Reduce el zoom horizontal de la línea.", Glyph::Minus, 1),
    ("zoom-in", "Acercar línea", "Amplía el zoom horizontal de la línea.", Glyph::Plus, 1),
    ("meters", "Medidores de audio", "Muestra u oculta los medidores de volumen.", Glyph::Meter, 6),
    ("copy", "Copiar clips", "Copia los materiales seleccionados.", Glyph::Copy, 3),
    ("paste", "Pegar clips", "Pega los materiales copiados.", Glyph::Copy, 3),
    ("duplicate", "Duplicar clip", "Crea otra copia del clip seleccionado.", Glyph::Copy, 3),
    ("mute", "Silenciar", "Silencia el audio del material seleccionado.", Glyph::VolumeOff, 6),
    ("select-all", "Seleccionar todo", "Selecciona los materiales de la línea de tiempo.", Glyph::Check, 3),
    ("deselect", "Deseleccionar", "Quita la selección de clips.", Glyph::Close, 3),
    ("shis-track-target", "Seguimiento de objetivo", "Inicia la selección visual de un objetivo en un video.", Glyph::Fit, 5),
    ("shis-track-cancel", "Cancelar seguimiento", "Detiene un seguimiento en curso.", Glyph::Close, 5),
    ("shis-toggle-clip-lock", "Bloquear clip", "Bloquea o desbloquea el clip elegido.", Glyph::Lock, 3),
    ("shis-clip-effects", "Efectos", "Abre los efectos del clip seleccionado.", Glyph::Sparkle, 5),
    ("shis-clip-effects-own", "Efectos Shis", "Abre la colección Shis del clip seleccionado.", Glyph::Wand, 5),
    ("shis-copy-framing", "Copiar encuadre", "Copia zoom y posición del clip de referencia.", Glyph::Copy, 5),
    ("shis-paste-framing", "Pegar encuadre", "Aplica el zoom y la posición a los clips seleccionados.", Glyph::Fit, 5),
    ("attributes", "Atributos y presets", "Copia, pega o guarda ajustes de edición por categorías.", Glyph::Sliders, 5),
    ("animations", "Animaciones", "Abre las entradas, salidas y bucles con vistas previas.", Glyph::Sparkle, 5),
    ("beats", "Detectar ritmo", "Analiza los golpes musicales del audio seleccionado.", Glyph::Music, 6),
    ("beats-cut", "Cortar al ritmo", "Divide el video en los golpes detectados de la canción.", Glyph::Split, 6),
    ("play", "Reproducir / pausa", "Inicia o pausa la reproducción.", Glyph::Play, 6),
    ("start", "Ir al inicio", "Mueve el cabezal al comienzo del proyecto.", Glyph::SkipBack, 6),
    ("end", "Ir al final", "Mueve el cabezal al final del proyecto.", Glyph::SkipForward, 6),
    ("step-back", "Fotograma anterior", "Retrocede un fotograma con precisión.", Glyph::StepBack, 6),
    ("step-forward", "Fotograma siguiente", "Avanza un fotograma con precisión.", Glyph::StepForward, 6),
    ("prev-edit", "Corte anterior", "Va al punto de edición anterior.", Glyph::SkipBack, 6),
    ("next-edit", "Corte siguiente", "Va al punto de edición siguiente.", Glyph::SkipForward, 6),
    ("preview-full", "Vista previa completa", "Amplía u oculta el monitor de reproducción.", Glyph::FullScreen, 5),
    ("save", "Guardar proyecto", "Guarda los cambios del proyecto.", Glyph::Check, 7),
    ("import", "Importar medios", "Abre el selector de videos, imágenes y audio.", Glyph::Import, 7),
    ("export", "Exportar video", "Abre las opciones de exportación.", Glyph::Export, 7),
    ("settings", "Configuración", "Abre los ajustes de Concat.", Glyph::Settings, 7),
    ("clip-fit", "Ajustar imagen al marco", "Muestra toda la imagen dentro del lienzo.", Glyph::Fit, 5),
    ("clip-fill", "Rellenar marco", "Amplía la imagen hasta cubrir todo el lienzo.", Glyph::Maximize, 5),
    ("detach", "Separar audio", "Extrae la pista de sonido del video seleccionado.", Glyph::Waveform, 6),
    ("reattach", "Reunir audio", "Vuelve a asociar el audio separado al video.", Glyph::Link, 6),
    ("export-audio", "Exportar audio del clip", "Exporta el sonido del material seleccionado.", Glyph::Music, 6),
    ("shis-caption-position-lane", "Igualar subtítulos de pista", "Usa la posición del subtítulo seleccionado en su pista.", Glyph::AlignCenterX, 7),
    ("shis-caption-position-all", "Igualar todos los subtítulos", "Aplica la posición del subtítulo seleccionado a todas las pistas de subtítulos.", Glyph::AlignCenterX, 7),
    ("lock", "Bloquear pista", "Activa o desactiva el bloqueo de la pista del clip.", Glyph::Lock, 3),
    ("add-text", "Agregar texto", "Inserta un título editable en el cabezal.", Glyph::TextMark, 7),
    ("adjustment", "Capa de ajuste", "Agrega una capa para modificar los clips de debajo.", Glyph::Sliders, 5),
    ("separator", "Separador", "Crea una división visual entre grupos de botones.", Glyph::None, 0),
];
const ORIGINAL: &[&str] = &[
    "add-track", "separator", "undo", "redo", "separator", "split", "razor", "merge",
    "separator", "delete-left", "delete-right", "delete", "separator", "verbs",
    "separator", "pan", "trim-follow", "separator", "snap", "playhead-snap", "magnetic", "linkage",
    "separator", "captions", "speak", "voiceover", "axis", "axis-options", "separator",
    "fit", "zoom-out", "zoom-in", "separator", "meters",
];

fn original() -> Vec<String> {
    ORIGINAL.iter().map(|id| (*id).to_owned()).collect()
}
fn known(id: &str) -> Option<&'static Tool> {
    TOOLS.iter().find(|tool| tool.0 == id)
}
fn card(tool: &Tool) -> ShisToolData {
    ShisToolData { id: tool.0.into(), label: tool.1.into(), description: tool.2.into(),
        glyph: tool.3, demo: tool.4 }
}
fn cards(ids: &[String]) -> Vec<ShisToolData> {
    ids.iter().filter_map(|id| known(id)).map(card).collect()
}
fn size(value: u8) -> u8 { if (12..=24).contains(&value) { value } else { 16 } }

#[derive(Default)]
pub(crate) struct ToolsState {
    draft: Option<Vec<String>>,
    draft_size: u8,
    original: bool,
    query: String,
    attributes_open: bool,
    clipboard: Option<ShisAttributePreset>,
    hover_id: String,
    hover_busy: bool,
    hover_cache: Vec<(String, Vec<slint::Image>)>,
    hover_failed: std::collections::HashSet<String>,
}

impl Studio {
    pub(crate) fn shis_hover_effect(&mut self, app: &App, id: &str) {
        self.shis_tools.hover_id = id.to_owned();
        let library = app.global::<Library>();
        library.set_shis_preview_id(id.into());
        if let Some((_, cached)) = self.shis_tools.hover_cache.iter().find(|(key, _)| key == id) {
            library.set_shis_preview_frames(ModelRc::new(VecModel::from(cached.clone())));
            return;
        }
        library.set_shis_preview_frames(ModelRc::new(VecModel::<slint::Image>::default()));
        if id.is_empty() || self.shis_tools.hover_busy || self.shis_tools.hover_failed.contains(id) { return; }
        self.shis_tools.hover_busy = true;
        let id = id.to_owned();
        let dir = self.host.dirs.data.join("shis-hover-cards");
        crate::host::spawn_long(
            move || {
                let frames = concat_host::cards::hover_preview(&dir, &id);
                (id, frames)
            },
            |studio, app, _, (id, frames)| {
                studio.shis_tools.hover_busy = false;
                let images: Vec<slint::Image> = frames.into_iter().filter_map(|bytes| {
                    let rgba = image::load_from_memory_with_format(&bytes, image::ImageFormat::Jpeg).ok()?.into_rgba8();
                    Some(slint::Image::from_rgba8(slint::SharedPixelBuffer::clone_from_slice(
                        rgba.as_raw(), rgba.width(), rgba.height())))
                }).collect();
                if images.is_empty() {
                    studio.shis_tools.hover_failed.insert(id);
                } else {
                    studio.shis_tools.hover_cache.push((id, images));
                    if studio.shis_tools.hover_cache.len() > 5 { studio.shis_tools.hover_cache.remove(0); }
                }
                let active = studio.shis_tools.hover_id.clone();
                if !active.is_empty() { studio.shis_hover_effect(app, &active); }
            }
        );
    }

    pub(crate) fn shis_toolbar_edit(&mut self, operation: &str, value: &str, at: i32) {
        match operation {
            "open" => {
                self.shis_tools.draft = Some(self.prefs.shis_toolbar.clone().unwrap_or_else(original));
                self.shis_tools.draft_size = size(self.prefs.shis_toolbar_icon_size);
                self.shis_tools.original = self.prefs.shis_toolbar.is_none();
                self.shis_tools.query.clear();
                self.pause();
            }
            "cancel" => self.shis_tools.draft = None,
            "apply" => {
                if let Some(draft) = self.shis_tools.draft.take() {
                    self.prefs.shis_toolbar = if self.shis_tools.original { None } else { Some(draft) };
                    self.prefs.shis_toolbar_icon_size = self.shis_tools.draft_size;
                    self.prefs.save(&self.host.dirs);
                }
            }
            "reset" => {
                self.shis_tools.draft = Some(original());
                self.shis_tools.original = true;
                self.shis_tools.draft_size = 16;
            }
            "search" => self.shis_tools.query = value.to_lowercase(),
            "size" => {
                self.shis_tools.draft_size = size(at as u8);
                self.shis_tools.original = false;
            }
            "drop" | "add" | "remove" => {
                let Some(draft) = self.shis_tools.draft.as_mut() else { return; };
                let index = usize::try_from(at).unwrap_or(draft.len()).min(draft.len());
                if operation == "remove" {
                    if index < draft.len() { draft.remove(index); }
                } else if let Some(from) = value.strip_prefix("shis-bar:").and_then(|s| s.parse::<usize>().ok()) {
                    if from >= draft.len() { return; }
                    let id = draft.remove(from);
                    let to = if from < index { index - 1 } else { index };
                    draft.insert(to.min(draft.len()), id);
                } else {
                    let id = value.strip_prefix("shis-add:").unwrap_or(value);
                    if known(id).is_none() || draft.len() >= 90 { return; }
                    let mut to = index;
                    if id != "separator" {
                        if let Some(from) = draft.iter().position(|held| held == id) {
                            draft.remove(from);
                            if from < to { to -= 1; }
                        }
                    }
                    draft.insert(to.min(draft.len()), id.to_owned());
                }
                self.shis_tools.original = false;
            }
            _ => {}
        }
    }

    pub(crate) fn publish_shis_tools(&self, app: &App) {
        let editor = app.global::<Editor>();
        editor.set_shis_toolbar_custom(self.prefs.shis_toolbar.is_some());
        editor.set_shis_toolbar_size(i32::from(size(self.prefs.shis_toolbar_icon_size)));
        editor.set_shis_toolbar_open(self.shis_tools.draft.is_some());
        editor.set_shis_attributes_open(self.shis_tools.attributes_open);
        editor.set_shis_attributes_copied(self.shis_tools.clipboard.is_some());
        if let Some(ids) = &self.prefs.shis_toolbar {
            let model: ModelRc<ShisToolData> = ModelRc::new(VecModel::from(cards(ids)));
            if !same_rows(&editor.get_shis_toolbar(), &model) { editor.set_shis_toolbar(model); }
        }
        if let Some(ids) = &self.shis_tools.draft {
            editor.set_shis_toolbar_draft_size(i32::from(self.shis_tools.draft_size));
            let model: ModelRc<ShisToolData> = ModelRc::new(VecModel::from(cards(ids)));
            if !same_rows(&editor.get_shis_toolbar_draft(), &model) { editor.set_shis_toolbar_draft(model); }
            let query = self.shis_tools.query.trim();
            let list: Vec<ShisToolData> = TOOLS.iter().filter(|tool| query.is_empty()
                || tool.1.to_lowercase().contains(query) || tool.2.to_lowercase().contains(query)
                || tool.0.contains(query)).map(card).collect();
            let model: ModelRc<ShisToolData> = ModelRc::new(VecModel::from(list));
            if !same_rows(&editor.get_shis_tool_catalogue(), &model) { editor.set_shis_tool_catalogue(model); }
        }
        if self.shis_tools.attributes_open {
            let names: Vec<SharedString> = self.prefs.shis_attribute_presets.keys()
                .map(|s| SharedString::from(s.as_str())).collect();
            let model: ModelRc<SharedString> = ModelRc::new(VecModel::from(names));
            if !same_rows(&editor.get_shis_attribute_presets(), &model) { editor.set_shis_attribute_presets(model); }
        }
    }

    pub(crate) fn shis_extra_tool(&mut self, id: &str) {
        match id {
            "attributes" => { self.shis_tools.attributes_open = true; self.pause(); }
            "animations" => {
                let Some(id) = self.sole_selection() else {
                    self.notify("Selecciona un material para editar sus animaciones.", true); return;
                };
                let kind = self.kind_by(&id);
                if !kind.is_visual() { return; }
                self.inspector_jump = (self.inspector_jump.0.wrapping_add(1),
                    if kind == Kind::Text { "Text" } else { "Video" }, "Animate");
            }
            "add-text" => self.place_at_playhead("text:default:Texto"),
            "adjustment" => self.place_adjustment_layer("Ajuste"),
            "beats" => self.set_beats_on(true),
            "beats-cut" => self.cut_on_beats(),
            "play" => self.play_toggle(),
            "step-back" | "step-forward" => {
                self.pause();
                let fps = self.frame_rate().round().max(1.0);
                let at = (self.playhead * fps).round()
                    + if id == "step-back" { -1.0 } else { 1.0 };
                self.seek(at / fps);
            }
            "shis-track-cancel" => { self.shis_cancel_track(); }
            "shis-track-target" | "shis-toggle-clip-lock" | "shis-clip-effects" |
            "shis-clip-effects-own" | "shis-copy-framing" | "shis-paste-framing" |
            "clip-fit" | "clip-fill" | "detach" | "reattach" | "export-audio" | "lock" |
            "shis-caption-position-lane" | "shis-caption-position-all" => {
                let target = self.selection.first().cloned();
                if let Some(target) = target { self.clip_action(&target, match id { "clip-fit" => "fit", "clip-fill" => "fill", _ => id }); }
                else { self.notify("Selecciona un clip primero.", true); }
            }
            _ => self.shortcut(id),
        }
    }

    fn shis_capture_attributes(&mut self, flags: [bool; 5]) -> Option<ShisAttributePreset> {
        self.flush_commit();
        let Some(id) = self.sole_selection() else {
            self.notify("Selecciona únicamente el clip de referencia.", true); return None;
        };
        let clip = self.clip(&id)?;
        let visual = self.kind(clip).is_visual();
        let sound = doc_view::has_sound(self.doc(), clip) || self.kind(clip) == Kind::Audio;
        let at = doc_view::content_at(clip, doc_view::tick(f64::from(self.playhead)));
        let p = &clip.picture;
        let value = |number| doc_view::value_at(number, at);
        let chain = |entries: &[model::Entry<Effect>]| {
            doc_view::chain(entries).into_iter().filter(|fx| fx.mask.is_none())
                .map(|fx| ShisEffectPreset {
                    id: fx.id.to_string(),
                    package: fx.package.clone(),
                    enabled: fx.enabled,
                    params: fx.params.iter().filter_map(|(key, param)| {
                        if param.keys.is_empty() {
                            param.value.map(|v| (key.clone(), v))
                        } else {
                            Some((key.clone(), doc_view::param_at(fx, key, at, param.value.unwrap_or(0.0))))
                        }
                    }).collect(),
                }).collect()
        };
        Some(ShisAttributePreset {
            transform: [value(&p.scale), value(&p.offset_x), value(&p.offset_y),
                value(&p.rotation), value(&p.stretch_x), value(&p.stretch_y), value(&p.opacity)],
            flips: [p.flip_h, p.flip_v],
            crop: p.crop.map(|r| [r.left, r.top, r.right, r.bottom]),
            blur: match &p.background { Some(model::Background::Blur { amount }) => Some(*amount), _ => None },
            effects: chain(&clip.effects),
            filters: chain(&clip.filters),
            enter: p.motion.enter.as_ref().map(|m| (m.name.clone(), doc_view::len_secs(m.len))),
            exit: p.motion.exit.as_ref().map(|m| (m.name.clone(), doc_view::len_secs(m.len))),
            repeat: p.motion.repeat.as_ref().map(|m| (m.name.clone(), doc_view::len_secs(m.lap), m.amount)),
            volume: value(&clip.sound.volume), fades: [doc_view::dur_secs(clip.sound.fade_in),
                doc_view::dur_secs(clip.sound.fade_out)], muted: clip.sound.muted,
            visual, sound, use_transform: flags[0], use_crop: flags[1], use_effects: flags[2],
            use_motion: flags[3], use_sound: flags[4],
        })
    }

    pub(crate) fn shis_attribute_action(&mut self, op: &str, name: &str, flags: [bool; 5]) {
        let name = name.trim();
        match op {
            "close" => self.shis_tools.attributes_open = false,
            "copy" | "save" => {
                if !flags.iter().any(|&v| v) {
                    self.notify("Elige al menos una categoría.", true); return;
                }
                if op == "save" && (name.is_empty() || name.chars().count() > 64) {
                    self.notify("Escribe un nombre de hasta 64 caracteres.", true); return;
                }
                let Some(look) = self.shis_capture_attributes(flags) else { return; };
                if op == "save" {
                    self.prefs.shis_attribute_presets.insert(name.to_owned(), look);
                    self.prefs.save(&self.host.dirs);
                    self.notify("Preset guardado.", false);
                } else {
                    self.shis_tools.clipboard = Some(look);
                    self.shis_tools.attributes_open = false;
                    self.notify("Atributos copiados. Selecciona los clips de destino y abre Atributos.", false);
                }
            }
            "delete-preset" => {
                if self.prefs.shis_attribute_presets.remove(name).is_some() {
                    self.prefs.save(&self.host.dirs);
                    self.notify("Preset eliminado.", false);
                }
            }
            "paste" | "load" => {
                let look = if op == "paste" { self.shis_tools.clipboard.clone() }
                    else { self.prefs.shis_attribute_presets.get(name).cloned() };
                let Some(look) = look else { self.notify("No hay atributos para aplicar.", true); return; };
                self.shis_apply_attributes(&look, flags);
            }
            _ => {}
        }
    }

    fn shis_apply_attributes(&mut self, look: &ShisAttributePreset, flags: [bool; 5]) {
        self.flush_commit();
        let mut commands = Vec::new();
        let mut count = 0;
        let to_chain = |saved: &[ShisEffectPreset]| -> Vec<Effect> {
            saved.iter().filter_map(|fx| {
                let id = doc_view::parse::<model::EffectId>(&fx.id)?;
                let mut effect = Effect::new(id, fx.package.clone());
                effect.enabled = fx.enabled;
                for (key, val) in &fx.params { doc_view::set_param(&mut effect, key, *val); }
                Some(effect)
            }).collect()
        };
        for id in &self.selection {
            let (Some(item), Some(clip)) = (doc_view::parse::<ItemId>(id), self.clip(id)) else { continue; };
            if self.clip_locked(id, clip.lane) { continue; }
            let visual = look.visual && self.kind(clip).is_visual();
            let sound = look.sound && (doc_view::has_sound(self.doc(), clip) || self.kind(clip) == Kind::Audio);
            let mut patch = ItemPatch::default();
            let before = commands.len();
            if visual && flags[0] && look.use_transform {
                let p = &clip.picture;
                let safe = [ &p.scale, &p.offset_x, &p.offset_y, &p.rotation, &p.stretch_x, &p.stretch_y ];
                // Never overwrite a user's hand-built transform keyframes.
                if safe.iter().all(|number| number.keys.is_empty()) {
                    let v = look.transform;
                    commands.push(Command::SetClipTransform { item, scale: Some(v[0]),
                        offset_x: Some(v[1]), offset_y: Some(v[2]), rotation: Some(v[3]),
                        stretch_x: Some(v[4]), stretch_y: Some(v[5]) });
                }
                if p.opacity.keys.is_empty() { patch.opacity = Some(look.transform[6]); }
                patch.flip_h = Some(look.flips[0]); patch.flip_v = Some(look.flips[1]);
            }
            if visual && flags[1] && look.use_crop {
                patch.crop = Some(look.crop.map(|r| model::Crop {
                    left:r[0], top:r[1], right:r[2], bottom:r[3] }));
                if let Some(amount) = look.blur { patch.background = Some(Some(model::Background::Blur { amount })); }
            }
            if visual && flags[2] && look.use_effects {
                patch.effects = Some(to_chain(&look.effects));
            }
            if visual && flags[3] && look.use_motion {
                let cap = doc_view::len_s(clip).max(0.05);
                let movement = |m: &(String, f64)| model::Move { name: m.0.clone(), len: doc_view::len(m.1.min(cap).max(0.05)) };
                patch.motion = Some(model::Motion {
                    enter: look.enter.as_ref().map(movement),
                    exit: look.exit.as_ref().map(movement),
                    repeat: look.repeat.as_ref().map(|m| model::Loop {
                        name: m.0.clone(), lap: doc_view::len(m.1.max(0.1)), amount: m.2 }),
                });
            }
            if sound && flags[4] && look.use_sound {
                if clip.sound.volume.keys.is_empty() { patch.volume = Some(look.volume); }
                patch.fade_in = Some(doc_view::dur(look.fades[0]));
                patch.fade_out = Some(doc_view::dur(look.fades[1]));
                patch.muted = Some(look.muted);
                patch.filters = Some(to_chain(&look.filters));
            }
            if patch != ItemPatch::default() { commands.push(Command::UpdateClip { item, patch }); }
            if commands.len() != before { count += 1; }
        }
        if commands.is_empty() {
            self.notify("No hay clips compatibles desbloqueados ni categorías activas.", true); return;
        }
        let token = self.toast.token;
        self.apply(Command::Batch { commands });
        if token == self.toast.token { self.notify(&format!("Atributos aplicados a {count} clips."), false); }
        self.shis_tools.attributes_open = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn default_toolbar_has_only_real_tools() {
        assert!(ORIGINAL.iter().all(|id| known(id).is_some()));
        let unique: std::collections::HashSet<_> = TOOLS.iter().map(|x| x.0).collect();
        assert_eq!(unique.len(), TOOLS.len());
    }
}
