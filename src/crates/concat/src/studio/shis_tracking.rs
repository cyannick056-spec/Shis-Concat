// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shis follow camera: a small user-selected target, classical optical flow
//! and appearance matching. The result is editable clip position keyframes.
use super::*;
use concat_core::time::Rational;
use concat_media::{DecodeOptions, Decoder, FrameSource};
use concat_vision::stabilize::track::{Gray, Pyramid};
use std::sync::atomic::{AtomicBool, Ordering};

const SAMPLE_STEP: f64 = 1.0 / 18.0;
const GRID: usize = 11;
const MAX_SIDE: u32 = 1280;
const LOST_SECONDS: f64 = 0.65;
type Point = (f32, f32);

#[derive(Clone, Debug)]
pub(super) struct TargetPick {
    clip: String,
    start: Option<Point>,
    end: Point,
}

struct TrackRequest {
    path: String,
    size: (u32, u32),
    from: f64,
    anchor: f64,
    to: f64,
    center: [f64; 2],
    half: [f64; 2],
}
#[derive(Clone, Debug)]
struct Sample {
    at: f64,
    u: f64,
    v: f64,
}
struct TrackResult {
    samples: Vec<Sample>,
    anchor: Sample,
    lost_at: Option<f64>,
}

fn dist(a: Point, b: Point) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}
fn median(values: &mut [f32]) -> f32 {
    values.sort_by(f32::total_cmp);
    values[values.len()/2]
}
fn bounded(center: Point, half: Point, gray: &Gray) -> bool {
    center.0.is_finite() && center.1.is_finite()
        && center.0 >= half.0 && center.1 >= half.1
        && center.0 + half.0 < gray.width as f32
        && center.1 + half.1 < gray.height as f32
}

/// A compact zero-mean unit vector for normalized cross correlation.
fn patch(gray: &Gray, center: Point, half: Point) -> Option<[f32; GRID*GRID]> {
    if !bounded(center, half, gray) { return None; }
    let mut values = [0.0; GRID*GRID];
    for y in 0..GRID {
        for x in 0..GRID {
            let u = x as f32 / (GRID-1) as f32 * 2.0 - 1.0;
            let v = y as f32 / (GRID-1) as f32 * 2.0 - 1.0;
            values[y*GRID+x] = gray.sample(center.0 + u*half.0, center.1 + v*half.1);
        }
    }
    let mean = values.iter().sum::<f32>() / values.len() as f32;
    let mut energy = 0.0;
    for v in &mut values { *v -= mean; energy += *v * *v; }
    if energy < 16.0 * values.len() as f32 { return None; }
    let norm = energy.sqrt();
    for v in &mut values { *v /= norm; }
    Some(values)
}
fn corr(a: &[f32; GRID*GRID], b: &[f32; GRID*GRID]) -> f32 {
    a.iter().zip(b).map(|(a,b)| a*b).sum()
}

/// Shi-Tomasi-like corner scores inside the target, rather than the scene.
/// A small local scan keeps the background from voting the object away.
fn local_points(gray: &Gray, center: Point, half: Point) -> Vec<Point> {
    let mut candidates = Vec::new();
    let rx = (half.0*0.88).max(2.0).ceil() as i32;
    let ry = (half.1*0.88).max(2.0).ceil() as i32;
    let stride = ((rx.max(ry) as f32/24.0).ceil() as usize).max(1);
    for dy in (-ry..=ry).step_by(stride) {
        for dx in (-rx..=rx).step_by(stride) {
            let p = (center.0 + dx as f32, center.1 + dy as f32);
            if !bounded(p, (3.0,3.0), gray) { continue; }
            let (mut xx, mut yy, mut xy) = (0.0f32,0.0f32,0.0f32);
            for j in -1..=1 { for i in -1..=1 {
                let x = p.0+i as f32;
                let y = p.1+j as f32;
                let a = (gray.sample(x+1.0,y)-gray.sample(x-1.0,y))*0.5;
                let b = (gray.sample(x,y+1.0)-gray.sample(x,y-1.0))*0.5;
                xx += a*a; yy += b*b; xy += a*b;
            }}
            let score = 0.5*(xx+yy-((xx-yy).powi(2)+4.0*xy*xy).sqrt());
            if score > 20.0 { candidates.push((score,p)); }
        }
    }
    candidates.sort_by(|a,b| b.0.total_cmp(&a.0));
    let mut points = Vec::new();
    for (_,p) in candidates {
        if points.iter().all(|&q| dist(p,q)>3.0) { points.push(p); }
        if points.len() >= 12 { break; }
    }
    points
}

/// Forward/backward checked LK, followed by a robust translation vote.
fn motion(previous: &Pyramid, next: &Pyramid, points: &[Point]) -> Option<Point> {
    let vectors: Vec<Point> = points.iter().filter_map(|&p| {
        let q = previous.flow(next,p)?;
        let back = next.flow(previous,q)?;
        (dist(back,p) <= 1.5).then_some((q.0-p.0,q.1-p.1))
    }).collect();
    if vectors.len() < 2 { return None; }
    let mut x: Vec<f32> = vectors.iter().map(|v| v.0).collect();
    let mut y: Vec<f32> = vectors.iter().map(|v| v.1).collect();
    let med = (median(&mut x),median(&mut y));
    let agree = vectors.iter().filter(|&&v| dist(v,med)<3.0).count();
    (agree >= 2 && agree * 2 >= points.len().max(2)).then_some(med)
}

struct Appearance {
    anchor: [f32; GRID*GRID],
    recent: [f32; GRID*GRID],
}
impl Appearance {
    fn new(gray: &Gray, p: Point, half: Point) -> Option<Self> {
        let anchor = patch(gray,p,half)?;
        Some(Self { anchor, recent: anchor })
    }
    fn score(&self, gray: &Gray, center: Point, half: Point) -> f32 {
        patch(gray,center,half).map_or(-2.0, |p| {
            0.83*corr(&p,&self.recent)+0.17*corr(&p,&self.anchor)
        })
    }
    fn update(&mut self, gray: &Gray, center: Point, half: Point) {
        if let Some(p) = patch(gray,center,half) && corr(&p,&self.recent)>0.86 {
            let mut energy = 0.0;
            for (r,v) in self.recent.iter_mut().zip(p) { *r = *r*0.93+v*0.07; energy += *r * *r; }
            if energy > 1e-7 {
                let n = energy.sqrt();
                self.recent.iter_mut().for_each(|r| *r /= n);
            }
        }
    }
    /// Coarse local search then one-pixel and subpixel refinement.
    fn locate(&self, gray: &Gray, guess: Point, half: Point, radius: i32, assisted: bool) -> Option<(Point,f32)> {
        let step = if radius <= 5 { 1 } else { 3 };
        let mut best = (guess,self.score(gray,guess,half));
        let mut seen = Vec::new();
        for dy in (-radius..=radius).step_by(step) {
            for dx in (-radius..=radius).step_by(step) {
                let p = (guess.0+dx as f32,guess.1+dy as f32);
                let score = self.score(gray,p,half);
                seen.push((p,score));
                if score > best.1 { best = (p,score); }
            }
        }
        let coarse = best.0;
        for dy in -6..=6 { for dx in -6..=6 {
            let p = (coarse.0+dx as f32*0.5,coarse.1+dy as f32*0.5);
            let score = self.score(gray,p,half);
            if score > best.1 { best = (p,score); }
        }}
        // A competing match far enough away to be a different target is
        // ambiguous. Optical flow can disambiguate a nearby match; a
        // recovery without flow must pass a stronger appearance test.
        let apart = (half.0.min(half.1)*0.7).max(5.0);
        let competitor = seen.into_iter().filter(|(p,_)| dist(*p,best.0)>apart)
            .map(|(_,s)|s).fold(-2.0f32,f32::max);
        if assisted && best.1 >= 0.53 || best.1 >= 0.77 && best.1-competitor >= 0.025 {
            Some(best)
        } else { None }
    }
}

fn decoder_size((w,h):(u32,u32)) -> (u32,u32) {
    let f = (f64::from(MAX_SIDE)/f64::from(w.max(h).max(1))).min(1.0);
    let even = |v:u32| ((f64::from(v)*f).round() as u32).max(2) & !1;
    (even(w),even(h))
}

// Decode only a short window for the reverse pass, never the entire clip into RAM.
fn open_at(req: &TrackRequest, at: f64) -> Result<Decoder,String> {
    let size=decoder_size(req.size);
    let options=DecodeOptions::default()
        .starting_at(Rational::approximate(at.max(0.0)).unwrap_or(Rational::ZERO))
        .scaled_to(size.0,size.1);
    Decoder::open(&req.path,&options).map_err(|e|e.to_string())
}

struct Tracker {
    previous: Pyramid,
    look: Appearance,
    points: Vec<Point>,
    center: Point,
    half: Point,
    velocity: Point,
    last_good: f64,
}
impl Tracker {
    fn new(req:&TrackRequest, gray:Gray, at:f64)->Result<(Self,Sample),String>{
        let w=gray.width as f32;
        let h=gray.height as f32;
        if w<24.0 || h<24.0 {return Err("Target frame too small".into());}
        let half=((req.half[0] as f32*w).clamp(4.0,(w*0.30).max(4.0)),
                  (req.half[1] as f32*h).clamp(4.0,(h*0.30).max(4.0)));
        let center=((req.center[0] as f32*w).clamp(half.0,w-half.0-1.0),
                    (req.center[1] as f32*h).clamp(half.1,h-half.1-1.0));
        let look=Appearance::new(&gray,center,half).ok_or_else(||"Target has too little visible detail. Select a slightly larger box.".to_owned())?;
        let points=local_points(&gray,center,half);
        let sample=Sample{at,u:f64::from(center.0/w),v:f64::from(center.1/h)};
        Ok((Self{previous:Pyramid::of(gray),look,points,center,half,velocity:(0.0,0.0),last_good:at},sample))
    }
    fn push(&mut self,at:f64,gray:Gray)->Option<Sample>{
        let w=gray.width as f32; let h=gray.height as f32;
        let next=Pyramid::of(gray);
        let flow=motion(&self.previous,&next,&self.points);
        let elapsed=(at-self.last_good).abs().max(SAMPLE_STEP);
        let prediction=(self.center.0+self.velocity.0*(elapsed/SAMPLE_STEP).min(6.0) as f32,
                        self.center.1+self.velocity.1*(elapsed/SAMPLE_STEP).min(6.0) as f32);
        let found=(if let Some((dx,dy))=flow {
            self.look.locate(next.base(),(self.center.0+dx,self.center.1+dy),self.half,4,true)
        }else{None}).or_else(||{
            let radius=(24.0+self.velocity.0.hypot(self.velocity.1)*2.0+(elapsed as f32*30.0)).clamp(24.0,70.0) as i32;
            self.look.locate(next.base(),prediction,self.half,radius,false)
        });
        let (p,score)=found?;
        let unit=(SAMPLE_STEP/elapsed).min(1.0) as f32;
        self.velocity=(0.4*self.velocity.0+0.6*(p.0-self.center.0)*unit,0.4*self.velocity.1+0.6*(p.1-self.center.1)*unit);
        self.center=p; self.last_good=at;
        if score>0.86 {self.look.update(next.base(),p,self.half);}
        self.points=local_points(next.base(),p,self.half);
        self.previous=next;
        Some(Sample{at,u:f64::from(p.0/w),v:f64::from(p.1/h)})
    }
}

fn track(request:&TrackRequest,cancelled:&AtomicBool,report:&mut dyn FnMut(f32))->Result<TrackResult,String>{
    let check=||if cancelled.load(Ordering::Relaxed){Err("cancelled".to_owned())}else{Ok(())};
    log::info!("shis tracking: decode anchor {:.3}s, source range {:.3}..{:.3}s, source {}x{}, target {:.4?}, half {:.4?}",request.anchor,request.from,request.to,request.size.0,request.size.1,request.center,request.half);
    let mut decoder=open_at(request,request.anchor)?;
    let (anchor_at,anchor_frame)=loop{
        check()?;
        let frame=decoder.next_frame().map_err(|e|e.to_string())?.ok_or_else(||"No target frame".to_owned())?;
        let at=decoder.position().map(|p|p.as_f64()).unwrap_or(request.anchor);
        if at+0.025>=request.anchor {break (at,frame);}
    };
    log::info!("shis tracking: anchor decoded at {:.3}s",anchor_at);
    let (mut forward,anchor)=Tracker::new(request,Gray::of_frame(&anchor_frame),anchor_at)?;
    let (mut backward,_)=Tracker::new(request,Gray::of_frame(&anchor_frame),anchor_at)?;
    drop(anchor_frame);
    let mut samples=vec![anchor.clone()];
    let mut lost_at=None;
    let mut last_sample=anchor_at;
    let total=(request.to-request.from).max(0.01);
    let mut next_progress=0.25;
    let mut progress=|done:f64|{
        let f=(done/total).clamp(0.0,1.0) as f32;
        if f>=next_progress{report(f);next_progress+=0.25;}
    };
    loop{
        check()?;
        let Some(frame)=decoder.next_frame().map_err(|e|e.to_string())? else{break;};
        let at=decoder.position().map(|p|p.as_f64()).unwrap_or(last_sample+SAMPLE_STEP);
        if at>request.to+0.01{break;}
        if at-last_sample<SAMPLE_STEP-0.004{continue;}
        last_sample=at;
        if let Some(sample)=forward.push(at,Gray::of_frame(&frame)){samples.push(sample);}
        else if at-forward.last_good>LOST_SECONDS{lost_at=Some(forward.last_good);break;}
        progress(at-anchor_at);
        if samples.len()>=12000{lost_at=Some(at);break;}
    }
    drop(decoder);
    log::info!("shis tracking: forward completed, {} samples, last confident {:.3}s",samples.len(),forward.last_good);
    if request.to-forward.last_good>LOST_SECONDS+0.1{lost_at=Some(forward.last_good);}
    // Seek one-second windows and replay each decoded window backwards.
    // The two trackers have separate appearance models anchored to the same frame.
    let mut right=anchor_at;
    let mut last_reverse=anchor_at;
    let mut reverse_lost=false;
    while right>request.from+0.01 && samples.len()<12000 && !reverse_lost {
        check()?;
        let left=(right-1.0).max(request.from);
        let mut decoder=open_at(request,left)?;
        let mut window=Vec::new();
        let mut last=left-SAMPLE_STEP;
        loop{
            check()?;
            let Some(frame)=decoder.next_frame().map_err(|e|e.to_string())? else{break;};
            let at=decoder.position().map(|p|p.as_f64()).unwrap_or(last+SAMPLE_STEP);
            if at>=right-0.001{break;}
            if at+0.005<left || at-last<SAMPLE_STEP-0.004{continue;}
            last=at;
            window.push((at,Gray::of_frame(&frame)));
        }
        for (at,gray) in window.into_iter().rev(){
            check()?;
            if last_reverse-at<SAMPLE_STEP*0.5{continue;}
            last_reverse=at;
            if let Some(sample)=backward.push(at,gray){samples.push(sample);}
            else if backward.last_good-at>LOST_SECONDS{lost_at=Some(backward.last_good);reverse_lost=true;break;}
            if samples.len()>=12000{lost_at=Some(at);break;}
        }
        right=left;
        progress((request.to-anchor_at).max(0.0)+(anchor_at-right));
    }
    if backward.last_good-request.from>LOST_SECONDS+0.1{lost_at=Some(backward.last_good);}
    log::info!("shis tracking: reverse completed, {} total samples, first confident {:.3}s, partial {:?}",samples.len(),backward.last_good,lost_at);
    if samples.len()<2{return Err("Not enough reliable target points. Try another frame or a tighter box.".into());}
    samples.sort_by(|a,b|a.at.total_cmp(&b.at));
    let original=samples.clone();
    for i in 1..samples.len()-1{
        let (a,b,c)=(&original[i-1],&original[i],&original[i+1]);
        if c.at-a.at<0.18 && (b.at-anchor.at).abs()>0.001{
            samples[i].u=a.u*0.18+b.u*0.64+c.u*0.18;
            samples[i].v=a.v*0.18+b.v*0.64+c.v*0.18;
        }
    }
    Ok(TrackResult{samples,anchor,lost_at})
}

/// Static zoom, crop, flips and rotation stay intact. The camera's X/Y
/// shifts are calculated from source movement in output-frame units.
#[derive(Clone, Copy)]
struct CameraMap {
    base_x: f64, base_y: f64,
    stage_x: f64, stage_y: f64,
    w: f64, h: f64, output_aspect: f64,
    sin: f64, cos: f64,
    source_x: f64, source_y: f64,
    flip_x: f64, flip_y: f64,
}
impl CameraMap {
    fn offset(&self, first: &Sample, sample: &Sample) -> (f64,f64) {
        let dx = (sample.u-first.u)/self.source_x*self.w*self.flip_x;
        let dy = (sample.v-first.v)/self.source_y*self.h*self.flip_y;
        let rx = dx*self.cos - dy*self.sin/self.output_aspect;
        let ry = dx*self.sin*self.output_aspect + dy*self.cos;
        (self.base_x+0.5-self.stage_x-rx, self.base_y+0.5-self.stage_y-ry)
    }
}

impl Studio {
    pub(super) fn shis_can_track(&self, clip: &Item) -> bool {
        self.kind(clip)==Kind::Video && !self.lane_locked(clip.lane)
            && doc_view::constant_speed(clip).is_some()
            && doc_view::speed(clip)>0.0
            && clip.picture.stabilize.is_none()
            && [&clip.picture.offset_x,&clip.picture.offset_y,&clip.picture.scale,
                &clip.picture.rotation,&clip.picture.stretch_x,&clip.picture.stretch_y]
                .iter().all(|number|number.keys.is_empty())
    }

    pub(super) fn shis_start_track(&mut self,id:&str) {
        log::info!("shis tracking: requested clip {id}, playhead {:.3}s",self.playhead);
        if self.shis_track_job.is_some() {
            log::warn!("shis tracking: another analysis is already running");
            self.notify(&t("studio.shisTrackBusy"),true);
            return;
        }
        self.flush_commit();
        let Some(clip)=self.clip(id).cloned() else { return; };
        if self.clip_locked(id,clip.lane) || !self.shis_can_track(&clip) {
            log::warn!("shis tracking: cannot start (locked={}, video={}, constant_speed={}, speed={}, stabilized={}, animated_transform={})",self.clip_locked(id,clip.lane),self.kind(&clip)==Kind::Video,doc_view::constant_speed(&clip).is_some(),doc_view::speed(&clip),clip.picture.stabilize.is_some(),[&clip.picture.offset_x,&clip.picture.offset_y,&clip.picture.scale,&clip.picture.rotation,&clip.picture.stretch_x,&clip.picture.stretch_y].iter().any(|v|!v.keys.is_empty()));
            self.notify(&t("studio.shisTrackNotReady"),true);
            return;
        }
        self.cancel_colour_pick();
        self.pause();
        self.end_hover();
        self.end_audition();
        self.crop_mode=None;
        self.selection=vec![id.to_owned()];
        self.transition_selected=None;
        let start=doc_view::start_s(&clip) as f32;
        let end=doc_view::end_s(&clip) as f32;
        if self.playhead<start || self.playhead>=end {
            self.seek(start+((end-start)*0.5).min(1.0));
        }
        self.shis_track_pick=Some(TargetPick{clip:id.to_owned(),start:None,end:(0.0,0.0)});
        log::info!("shis tracking: awaiting target rectangle at {:.3}s",self.playhead);
        self.notify(&t("studio.shisTrackPickHint"),false);
    }

    pub(super) fn shis_track_press(&mut self,x:f32,y:f32)->bool {
        let Some(pick)=self.shis_track_pick.as_mut() else { return false; };
        let p=(x.clamp(0.0,1.0),y.clamp(0.0,1.0));
        pick.start=Some(p);pick.end=p;
        self.gesture=Gesture::None;
        self.stage_guides.clear();
        true
    }
    pub(super) fn shis_track_drag(&mut self,x:f32,y:f32)->bool {
        let Some(pick)=self.shis_track_pick.as_mut() else { return false; };
        let Some(start)=pick.start else { log::warn!("shis tracking: released without a target press"); return true; };
        pick.end=(x.clamp(0.0,1.0),y.clamp(0.0,1.0));
        self.stage_guides=vec![
            StageGuideData{vertical:true,at:start.0},StageGuideData{vertical:true,at:pick.end.0},
            StageGuideData{vertical:false,at:start.1},StageGuideData{vertical:false,at:pick.end.1},
        ];
        true
    }
    pub(super) fn shis_cancel_track(&mut self)->bool {
        let picking=self.shis_track_pick.take().is_some();
        if picking { self.stage_guides.clear(); log::info!("shis tracking: target pick cancelled"); }
        if let Some(job)=self.shis_track_job.as_ref() {
            if !job.swap(true,Ordering::Relaxed){log::info!("shis tracking: cancellation requested");}
            return true;
        }
        picking
    }

    pub(super) fn shis_track_release(&mut self)->bool {
        let Some(pick)=self.shis_track_pick.take() else { return false; };
        self.stage_guides.clear();
        let Some(start)=pick.start else { return true; };
        let Some(clip)=self.clip(&pick.clip).cloned() else { return true; };
        if self.clip_locked(&pick.clip,clip.lane) || !self.shis_can_track(&clip) { self.notify(&t("studio.shisTrackNotReady"),true); return true; }
        if f64::from(self.playhead)<doc_view::start_s(&clip) || f64::from(self.playhead)>=doc_view::end_s(&clip) {
            self.shis_start_track(&pick.clip);
            return true;
        }
        let Some(media)=doc_view::media_of(self.committed(),&clip).cloned() else { return true; };
        let Some(size)=media.size else { self.notify(&t("studio.shisTrackNotReady"),true);return true; };
        let size=(size.width.get(),size.height.get());
        let (x,y)=((start.0+pick.end.0)*0.5,(start.1+pick.end.1)*0.5);
        if !self.footprint(&clip).contains(f64::from(x), f64::from(y), self.output_size()) {
            log::warn!("shis tracking: target outside selected clip's visible footprint");
            self.shis_start_track(&pick.clip);
            return true;
        }
        let center=self.stage_to_source(&clip,f64::from(x),f64::from(y));
        if center.iter().any(|v|!v.is_finite()||*v<0.0||*v>1.0) {
            log::warn!("shis tracking: invalid source coordinates {center:?}");
            self.notify(&t("studio.shisTrackPickHint"),true);
            return true;
        }
        let corners=[start,(start.0,pick.end.1),(pick.end.0,start.1),pick.end];
        let mut half=[0.0f64;2];
        for p in corners {
            let uv=self.stage_to_source(&clip,f64::from(p.0),f64::from(p.1));
            half[0]=half[0].max((uv[0]-center[0]).abs());
            half[1]=half[1].max((uv[1]-center[1]).abs());
        }
        if dist(start,pick.end)<0.005 {
            half=[12.0/f64::from(size.0.max(1)),12.0/f64::from(size.1.max(1))];
        }
        let footprint=self.footprint(&clip);
        let (width,height)=self.output_size();
        let (sin,cos)=footprint.rotation.to_radians().sin_cos();
        let (source_x,source_y)=clip.picture.crop.map_or((1.0,1.0),|crop|
            ((1.0-crop.left-crop.right).max(0.1),(1.0-crop.top-crop.bottom).max(0.1)));
        let map=CameraMap{
            base_x:clip.picture.offset_x.value,base_y:clip.picture.offset_y.value,
            stage_x:f64::from(x),stage_y:f64::from(y),w:footprint.w,h:footprint.h,
            output_aspect:f64::from(width.max(1))/f64::from(height.max(1)),
            sin,cos,source_x,source_y,
            flip_x:if clip.picture.flip_h {-1.0}else{1.0},
            flip_y:if clip.picture.flip_v {-1.0}else{1.0},
        };
        let speed=doc_view::speed(&clip);
        let from=doc_view::in_point_s(&clip);
        let to=from+doc_view::len_s(&clip)*speed;
        let anchor=doc_view::source_second(&clip,f64::from(self.playhead)).clamp(from,to);
        let request=TrackRequest{path:media.path,size,from,anchor,to,center,half};
        let cancelled=Arc::new(AtomicBool::new(false));
        self.shis_track_job=Some(Arc::clone(&cancelled));
        log::info!("shis tracking: target selected and background analysis queued");
        self.notify(&t("studio.shisTrackWorking"),false);
        let id=pick.clip;
        let epoch=crate::host::project_epoch();
        spawn_long_in_project(
            move || {
                let result=track(&request,&cancelled,&mut |fraction|{
                    log::info!("shis tracking: {:.0}% analysed",fraction*100.0);
                    on_ui_in_project(epoch,move |studio,_,_| {
                        if studio.shis_track_job.as_ref().is_some_and(|job|!job.load(Ordering::Relaxed)){
                            studio.notify(&format!("{} {}%", t("studio.shisTrackWorking"),(fraction*100.0).round() as i32),false);
                        }
                    });
                });
                (id,clip,map,from,speed,cancelled,result)
            },
            |studio,_,_,(id,original,map,from,speed,cancelled,result)| {
                studio.shis_track_job=None;
                if cancelled.load(Ordering::Relaxed) {
                    log::info!("shis tracking: cancelled before applying any keyframes");
                    studio.notify(&t("studio.shisTrackCancelled"),false);
                    return;
                }
                let result=match result {
                    Ok(result)=>result,
                    Err(error)=>{log::warn!("shis tracking: analysis failed: {error}");studio.notify(&format!("{}: {}",t("studio.shisTrackFailed"),error),true);return;}
                };
                if studio.clip(&id)!=Some(&original) || studio.clip_locked(&id,original.lane) || !studio.shis_can_track(&original) {
                    log::warn!("shis tracking: clip changed or locked while analysis was running");
                    studio.notify(&t("studio.shisTrackChanged"),true);return;
                }
                let Some(item)=doc_view::parse::<ItemId>(&id) else {return;};
                let first=&result.anchor;
                let mut commands=Vec::with_capacity(result.samples.len()*2);
                let start=doc_view::start_s(&original);
                for sample in &result.samples {
                    let time=start+((sample.at-from)/speed).clamp(0.0,doc_view::len_s(&original));
                    let at=doc_view::content_at(&original,doc_view::tick(time));
                    let (x,y)=map.offset(first,sample);
                    for (property,value) in [(KeyProperty::OffsetX,x),(KeyProperty::OffsetY,y)] {
                        commands.push(Command::SetClipKey{item,property,at,value,ease:model::Ease::LINEAR});
                    }
                }
                studio.apply(Command::Batch{commands});
                if !studio.clip(&id).is_some_and(|clip| !clip.picture.offset_x.keys.is_empty() && !clip.picture.offset_y.keys.is_empty()) { log::warn!("shis tracking: document refused keyframes"); return; }
                log::info!("shis tracking: applied {} position samples, partial at {:?}",result.samples.len(),result.lost_at);
                studio.selection=vec![id];
                studio.seek((start+(result.anchor.at-from)/speed) as f32);
                if let Some(lost)=result.lost_at {
                    studio.notify(&format!("{} {:.2}s", t("studio.shisTrackPartial"), start+(lost-from)/speed),true);
                } else {
                    studio.notify(&t("studio.shisTrackDone"),false);
                }
            }
        );
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn picture(cx:i32,cy:i32)->Gray {
        let mut g=Gray::filled(120,90,18.0);
        for y in -8i32..=8 {for x in -9i32..=9 {
            g.data[(cy+y) as usize*g.width+(cx+x) as usize]=if (x*7+y*11).rem_euclid(23)<11 {220.0}else{70.0};
        }}
        g
    }
    #[test]
    fn appearance_finds_the_translated_small_target_and_rejects_blank() {
        let a=picture(40,35); let b=picture(47,39);
        let look=Appearance::new(&a,(40.0,35.0),(9.0,8.0)).unwrap();
        let (p,_)=look.locate(&b,(45.0,37.0),(9.0,8.0),10,true).unwrap();
        assert!(dist(p,(47.0,39.0))<1.0, "{p:?}");
        assert!(look.locate(&Gray::filled(120,90,18.0),(47.0,39.0),(9.0,8.0),10,false).is_none());
    }
    #[test]
    fn camera_centres_and_compensates_source_motion() {
        let map=CameraMap{base_x:0.0,base_y:0.0,stage_x:0.7,stage_y:0.3,w:2.0,h:1.0,output_aspect:0.5625,sin:0.0,cos:1.0,source_x:1.0,source_y:1.0,flip_x:1.0,flip_y:1.0};
        let a=Sample{at:0.0,u:0.6,v:0.4};let b=Sample{at:1.0,u:0.7,v:0.5};
        let (x,y)=map.offset(&a,&b);
        assert!((x+0.4).abs()<1e-6 && (y-0.1).abs()<1e-6);
    }
}
