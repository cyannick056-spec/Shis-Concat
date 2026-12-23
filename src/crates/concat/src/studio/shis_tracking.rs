// SPDX-License-Identifier: AGPL-3.0-or-later
//! Shis follow camera: source-frame selection, confidence-gated classical
//! optical flow + appearance matching, review, and editable keyframes.
use super::*;
use concat_core::{frame::Frame, time::Rational};
use concat_media::{DecodeOptions, Decoder, FrameSource};
use concat_vision::stabilize::track::{Gray, Pyramid};
use std::sync::atomic::{AtomicBool, Ordering};

#[path = "shis_focus_precision.rs"]
mod focus_precision;
use focus_precision::PrecisionTracker;

const GRID: usize = 15;
const MAX_SAMPLES: usize = 18000;
type Point = (f32, f32);

#[derive(Clone, Copy, Debug)]
struct AnalysisConfig {
    step: f64, max_side: u32, search: f32, confidence: f32, recover: f64, adapt: bool, focus: bool,
}
impl AnalysisConfig {
    fn from(opts: &ShisTrackOptions) -> Self {
        let (hz, max_side) = match opts.precision.clamp(0,4) {
            0 => (15.0, 960), 1 => (24.0, 1600), 2 => (30.0, 2160), 3 => (30.0, 2560), _ => (60.0, 2560),
        };
        Self { step: 1.0/hz, max_side, search: opts.search.clamp(0.,100.)/100.,
            confidence: opts.confidence.clamp(0.,100.)/100.,
            recover: f64::from(opts.recovery.clamp(0.15,2.0)), adapt: opts.adapt_size || opts.auto_zoom, focus: opts.precision==4 }
    }
}
struct TrackRequest {
    path: String, size: (u32,u32), from: f64, anchor: f64, to: f64,
    center: [f64;2], half: [f64;2], config: AnalysisConfig,
}
#[derive(Clone, Debug)]
struct Sample { at: f64, u: f64, v: f64, size: f64 }
struct TrackResult { samples: Vec<Sample>, anchor: Sample, lost_at: Option<f64>, focus:bool, missed:usize }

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
        if points.len() >= 18 { break; }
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
    (agree >= 2 && agree * 2 >= vectors.len().max(2)).then_some(med)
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
    fn locate(&self, gray: &Gray, guess: Point, half: Point, radius: i32, assisted: bool, confidence: f32) -> Option<(Point,f32)> {
        let step = if radius <= 5 { 1 } else if half.0.min(half.1) < 9.0 { 2 } else { 3 };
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
        let assisted_min = 0.43 + confidence * 0.24;
        let recovery_min = 0.64 + confidence * 0.20;
        let separation = 0.016 + confidence * 0.035;
        if assisted && best.1 >= assisted_min || best.1 >= recovery_min && best.1-competitor >= separation {
            Some(best)
        } else { None }
    }
}


fn decoder_size((w,h):(u32,u32), max_side:u32) -> (u32,u32) {
    let f = (f64::from(max_side)/f64::from(w.max(h).max(1))).min(1.);
    let even = |v:u32| ((f64::from(v)*f).round() as u32).max(2) & !1;
    (even(w),even(h))
}
fn open_at(path: &str, size:(u32,u32), max_side:u32, at:f64) -> Result<Decoder,String> {
    let size=decoder_size(size,max_side);
    let options=DecodeOptions::default()
        .starting_at(Rational::approximate(at.max(0.)).unwrap_or(Rational::ZERO))
        .scaled_to(size.0,size.1);
    Decoder::open(path,&options).map_err(|e|e.to_string())
}
fn read_anchor(decoder: &mut Decoder, requested: f64, check: &dyn Fn()->Result<(),String>)
    -> Result<(f64,Frame),String> {
    let mut prior = None;
    loop {
        check()?;
        let Some(frame) = decoder.next_frame().map_err(|e|e.to_string())? else {
            return prior.ok_or_else(|| "No se encontró un fotograma en ese punto.".to_owned());
        };
        let at = decoder.position().map(|p|p.as_f64()).unwrap_or(requested);
        if at+0.006>=requested { return Ok((at,frame)); }
        prior = Some((at,frame));
    }
}

struct Tracker {
    previous: Pyramid, look: Appearance, points: Vec<Point>,
    center: Point, half: Point, base: Point, velocity: Point, last_good: f64,
    config: AnalysisConfig,
}
impl Tracker {
    fn new(req:&TrackRequest, gray:Gray, at:f64)->Result<(Self,Sample),String>{
        let w=gray.width as f32; let h=gray.height as f32;
        if w<24.0 || h<24.0 {return Err("Fotograma demasiado pequeño.".into());}
        let half=((req.half[0] as f32*w).clamp(3.0,(w*0.30).max(3.0)),
                  (req.half[1] as f32*h).clamp(3.0,(h*0.30).max(3.0)));
        let center=((req.center[0] as f32*w).clamp(half.0,w-half.0-1.0),
                    (req.center[1] as f32*h).clamp(half.1,h-half.1-1.0));
        let look=Appearance::new(&gray,center,half).ok_or_else(||"El objetivo tiene poco contraste. Selecciona un cuadro con más detalles del objeto.".to_owned())?;
        let points=local_points(&gray,center,half);
        let sample=Sample{at,u:f64::from(center.0/w),v:f64::from(center.1/h),size:1.};
        Ok((Self{previous:Pyramid::of(gray),look,points,center,half,base:half,
            velocity:(0.,0.),last_good:at,config:req.config},sample))
    }
    fn push(&mut self,at:f64,gray:Gray)->Option<Sample>{
        let w=gray.width as f32; let h=gray.height as f32;
        let next=Pyramid::of(gray);
        let flow=motion(&self.previous,&next,&self.points);
        let elapsed=(at-self.last_good).abs().max(self.config.step);
        let prediction=(self.center.0+self.velocity.0*(elapsed/self.config.step).min(8.0) as f32,
                        self.center.1+self.velocity.1*(elapsed/self.config.step).min(8.0) as f32);
        let base_radius=(14.0 + 40.0*self.config.search)
            * (w.max(h)/1280.0).clamp(0.75,2.0);
        let radius=(base_radius+self.velocity.0.hypot(self.velocity.1)*2.4
            + elapsed as f32*45.0).clamp(12.0,150.0) as i32;
        let assisted_radius=(4.0+6.0*self.config.search) as i32;
        let mut half=self.half;
        let locate = |guess, half, radius, assisted| {
            self.look.locate(next.base(),guess,half,radius,assisted,self.config.confidence)
        };
        let mut found=(if let Some((dx,dy))=flow {
            locate((self.center.0+dx,self.center.1+dy),half,assisted_radius,true)
        }else{None}).or_else(||locate(prediction,half,radius,false));
        // Size changes can otherwise defeat a fixed template. Probe a few
        // alternative sizes only when a normal match has failed.
        if found.is_none() && self.config.adapt {
            for factor in [0.82f32,1.18] {
                let alt=((self.half.0*factor).clamp(self.base.0*0.55,self.base.0*2.2),
                         (self.half.1*factor).clamp(self.base.1*0.55,self.base.1*2.2));
                if let Some(candidate)=locate(prediction,alt,(radius/2).max(12),false) {
                    if found.as_ref().is_none_or(|best|candidate.1>best.1) {
                        found=Some(candidate); half=alt;
                    }
                }
            }
        }
        let (p,mut score)=found?;
        // Small scale corrections are only accepted when appearance improves,
        // limiting cumulative drift and keeping the original identity involved.
        if self.config.adapt && score>0.70 {
            let mut best=(half,score);
            for factor in [0.90f32,0.95,1.05,1.10] {
                let alt=((half.0*factor).clamp(self.base.0*0.55,self.base.0*2.2),
                         (half.1*factor).clamp(self.base.1*0.55,self.base.1*2.2));
                let alternative=self.look.score(next.base(),p,alt);
                if alternative>best.1+0.015 {best=(alt,alternative);}
            }
            half=best.0; score=best.1;
        }
        let unit=(self.config.step/elapsed).min(1.) as f32;
        self.velocity=(0.42*self.velocity.0+0.58*(p.0-self.center.0)*unit,
                       0.42*self.velocity.1+0.58*(p.1-self.center.1)*unit);
        self.center=p; self.half=half; self.last_good=at;
        if score>0.86 {self.look.update(next.base(),p,half);}
        self.points=local_points(next.base(),p,half); self.previous=next;
        let scale=((half.0/self.base.0)*(half.1/self.base.1)).sqrt();
        Some(Sample{at,u:f64::from(p.0/w),v:f64::from(p.1/h),size:f64::from(scale)})
    }
}


enum TrackFrame { Gray(Gray), Rgb{pixels:Vec<u8>,width:usize,height:usize} }
impl TrackFrame{
    fn from_frame(frame:Frame,focus:bool)->Self{
        if !focus{return Self::Gray(Gray::of_frame(&frame));}
        let (width,height)=(frame.width() as usize,frame.height() as usize);
        let pixels=if frame.bytes_per_pixel()==4{frame.into_pixels()}else{frame.pixels().chunks_exact(8).flat_map(|p|[p[1],p[3],p[5],p[7]]).collect()};
        Self::Rgb{pixels,width,height}
    }
}
enum TrackEngine{
    Flow(Tracker),
    Focus{tracker:PrecisionTracker,last_good:f64,width:f32,height:f32,config:AnalysisConfig},
}
impl TrackEngine{
    fn new(req:&TrackRequest,frame:&TrackFrame,at:f64)->Result<(Self,Sample),String>{
        match frame{
            TrackFrame::Gray(gray)=>{let (t,s)=Tracker::new(req,gray.clone(),at)?;Ok((Self::Flow(t),s))}
            TrackFrame::Rgb{pixels,width,height}=>{
                let (w,h)=(*width as f32,*height as f32);
                let center=(req.center[0] as f32*w,req.center[1] as f32*h);
                let half=((req.half[0] as f32*w).clamp(2.,(w*0.30).max(2.)),(req.half[1] as f32*h).clamp(2.,(h*0.30).max(2.)));
                let tracker=PrecisionTracker::new(pixels,*width,*height,center,half).ok_or("No se pudo preparar el patrón RGB. Marca un detalle distinguible.")?;
                let p=tracker.center();let s=Sample{at,u:f64::from(p.0/w),v:f64::from(p.1/h),size:1.};
                Ok((Self::Focus{tracker,last_good:at,width:w,height:h,config:req.config},s))
            }
        }
    }
    fn last_good(&self)->f64{match self{Self::Flow(t)=>t.last_good,Self::Focus{last_good,..}=>*last_good}}
    fn push(&mut self,at:f64,frame:TrackFrame)->Option<Sample>{
        match (self,frame){
            (Self::Flow(t),TrackFrame::Gray(gray))=>t.push(at,gray),
            (Self::Focus{tracker,last_good,width,height,config},TrackFrame::Rgb{pixels,..})=>{
                let elapsed=(at-*last_good).abs().max(config.step);
                let radius=((12.+config.search*55.)*((*width).max(*height)/1280.).clamp(0.75,2.)+elapsed as f32*45.).clamp(12.,140.) as i32;
                let (p,scale)=tracker.locate(&pixels,radius,config.confidence,config.adapt)?;
                *last_good=at;Some(Sample{at,u:f64::from(p.0 / *width),v:f64::from(p.1 / *height),size:f64::from(scale)})
            }
            _=>None,
        }
    }
}

fn track(req:&TrackRequest,cancelled:&AtomicBool,report:&mut dyn FnMut(f32))->Result<TrackResult,String>{
    let check=||if cancelled.load(Ordering::Relaxed){Err("cancelled".to_owned())}else{Ok(())};
    let mut decoder=open_at(&req.path,req.size,req.config.max_side,req.anchor)?;
    let (anchor_at,anchor_frame)=read_anchor(&mut decoder,req.anchor,&check)?;
    let anchor_frame=TrackFrame::from_frame(anchor_frame,req.config.focus);
    let (mut forward,anchor)=TrackEngine::new(req,&anchor_frame,anchor_at)?;
    let (mut backward,_)=TrackEngine::new(req,&anchor_frame,anchor_at)?;
    drop(anchor_frame);
    let mut samples=vec![anchor.clone()];
    let mut lost_at=None;
    let mut missed=0usize;
    let step=req.config.step;
    let total=(req.to-req.from).max(0.01);
    let mut next_progress=0.05;
    let mut progress=|done:f64| {
        let f=(done/total).clamp(0.,1.) as f32;
        if f>=next_progress {report(f);next_progress=f+0.05;}
    };
    let mut due=anchor_at+step;
    let mut last=anchor_at;
    while req.to>anchor_at+0.001 {
        check()?;
        let Some(frame)=decoder.next_frame().map_err(|e|e.to_string())? else{break;};
        let at=decoder.position().map(|p|p.as_f64()).unwrap_or(last+step);
        if at>req.to+0.01 {break;}
        if at+step*0.35<due || at<=last+0.001 {continue;}
        last=at; while due<=at+step*0.35 {due+=step;}
        if let Some(sample)=forward.push(at,TrackFrame::from_frame(frame,req.config.focus)){samples.push(sample);}
        else {missed+=1;if at-forward.last_good()>req.config.recover{lost_at=Some(forward.last_good());break;}}
        progress(at-anchor_at);
        if samples.len()>=MAX_SAMPLES {lost_at=Some(at);break;}
    }
    drop(decoder);
    if req.to-forward.last_good()>req.config.recover.max(step*3.) {lost_at=Some(forward.last_good());}
    // Short reverse windows bound memory at full-HD/1440p: never hoard
    // seconds of raw frames alongside the editor on an 8 GB machine.
    let mut right=anchor_at;
    let mut last_reverse=anchor_at;
    let mut reverse_lost=false;
    let window_seconds=if req.config.focus {0.10} else if req.config.max_side>=1600 {0.34} else {0.70};
    while right>req.from+0.01 && samples.len()<MAX_SAMPLES && !reverse_lost {
        check()?;
        let left=(right-window_seconds).max(req.from);
        let mut decoder=open_at(&req.path,req.size,req.config.max_side,left)?;
        let mut window=Vec::new();
        let mut due=left;
        let mut last=left-step;
        loop{
            check()?;
            let Some(frame)=decoder.next_frame().map_err(|e|e.to_string())? else{break;};
            let at=decoder.position().map(|p|p.as_f64()).unwrap_or(last+step);
            if at>=right-0.001 {break;}
            if at+0.005<left || at+step*0.35<due || at<=last+0.001 {continue;}
            last=at; while due<=at+step*0.35 {due+=step;}
            window.push((at,TrackFrame::from_frame(frame,req.config.focus)));
        }
        for (at,frame) in window.into_iter().rev(){
            check()?;
            if last_reverse-at<step*0.35 {continue;}
            last_reverse=at;
            if let Some(sample)=backward.push(at,frame){samples.push(sample);}
            else {missed+=1;if backward.last_good()-at>req.config.recover{lost_at=Some(backward.last_good());reverse_lost=true;break;}}
            if samples.len()>=MAX_SAMPLES {lost_at=Some(at);break;}
        }
        right=left;
        progress((req.to-anchor_at).max(0.)+(anchor_at-right));
    }
    if backward.last_good()-req.from>req.config.recover.max(step*3.){lost_at=Some(backward.last_good());}
    if samples.len()<2 {return Err("No hay suficientes puntos fiables. Prueba un cuadro algo más grande o un fotograma distinto.".into());}
    samples.sort_by(|a,b|a.at.total_cmp(&b.at));
    report(1.0);
    Ok(TrackResult{samples,anchor,lost_at,focus:req.config.focus,missed})
}

/// Offline symmetric smoothing: no intentional lag, with exact anchor
/// and endpoint preservation. Never blend across a missing stretch.
fn smooth_one(result:&TrackResult, i:usize, amount:f32)->Sample {
    let b=&result.samples[i];
    let strength=f64::from(amount.clamp(0.,100.))/100.;
    if strength<=0.001 || i==0 || i+1==result.samples.len() ||
        (b.at-result.anchor.at).abs()<0.001 {return b.clone();}
    let radius=0.04+strength*0.38;
    let sigma=(radius*0.52).max(0.01);
    let mut sum=1.; let (mut u,mut v,mut size)=(b.u,b.v,b.size);
    for direction in [-1isize,1] {
        let mut at=i as isize; let mut previous=b.at;
        loop {
            at+=direction;
            if at<0 || at>=result.samples.len() as isize {break;}
            let a=&result.samples[at as usize];
            if (a.at-previous).abs()>0.20 || (a.at-b.at).abs()>radius {break;}
            let weight=(-0.5*((a.at-b.at)/sigma).powi(2)).exp()*strength;
            sum+=weight;u+=a.u*weight;v+=a.v*weight;size+=a.size*weight;
            previous=a.at;
        }
    }
    let (mut u,mut v)=(u/sum,v/sum);
    if result.focus {u=u.clamp(b.u-0.003,b.u+0.003);v=v.clamp(b.v-0.003,b.v+0.003);}
    Sample{at:b.at,u,v,size:size/sum}
}
fn sample_at(result:&TrackResult, at:f64, amount:f32)->Sample {
    let n=result.samples.len();
    let i=result.samples.partition_point(|s|s.at<at);
    if i==0{return smooth_one(result,0,amount);}
    if i>=n{return smooth_one(result,n-1,amount);}
    let a=smooth_one(result,i-1,amount);
    let b=smooth_one(result,i,amount);
    let w=((at-a.at)/(b.at-a.at).max(1e-6)).clamp(0.,1.);
    Sample{at,u:a.u+(b.u-a.u)*w,v:a.v+(b.v-a.v)*w,size:a.size+(b.size-a.size)*w}
}

#[derive(Clone, Copy, Debug)]
struct CameraMap {
    fit_w:f64,fit_h:f64, aspect:f64,rotation:f64,
    left:f64,top:f64,crop_w:f64,crop_h:f64,flip_x:f64,flip_y:f64,
}
impl CameraMap {
    fn new(clip:&Item, size:(u32,u32), output:(u32,u32))->Self {
        let p=&clip.picture;
        let (left,top,crop_w,crop_h)=p.crop.map_or((0.,0.,1.,1.),|r|
            (r.left,r.top,(1.-r.left-r.right).max(0.1),(1.-r.top-r.bottom).max(0.1)));
        let (ow,oh)=(f64::from(output.0.max(1)),f64::from(output.1.max(1)));
        let (sw,sh)=(f64::from(size.0.max(1))*crop_w,f64::from(size.1.max(1))*crop_h);
        let fit=(ow/sw).min(oh/sh);
        Self{fit_w:sw*fit/ow*p.stretch_x.value,fit_h:sh*fit/oh*p.stretch_y.value,
            aspect:ow/oh,rotation:p.rotation.value,left,top,crop_w,crop_h,
            flip_x:if p.flip_h{-1.}else{1.},flip_y:if p.flip_v{-1.}else{1.}}
    }
    fn project(&self, s:&Sample, zoom:f64)->(f64,f64) {
        let (sin,cos)=self.rotation.to_radians().sin_cos();
        let dx=((s.u-self.left)/self.crop_w-0.5)*self.fit_w*zoom*self.flip_x;
        let dy=((s.v-self.top)/self.crop_h-0.5)*self.fit_h*zoom*self.flip_y;
        (dx*cos-dy*sin/self.aspect,dx*sin*self.aspect+dy*cos)
    }
    fn camera(&self, anchor:&Sample, sample:&Sample, opts:&ShisTrackOptions)->(f64,f64,f64) {
        let (sin,cos)=self.rotation.to_radians().sin_cos();
        let req_x=(cos.abs()+sin.abs()/self.aspect)/2.;
        let req_y=(sin.abs()*self.aspect+cos.abs())/2.;
        let min_zoom=(2.*req_x/self.fit_w).max(2.*req_y/self.fit_h);
        let adaptive=if opts.auto_zoom {1./sample.size.clamp(0.67,1.5)} else {1.};
        let mut zoom=(f64::from(opts.zoom)*adaptive).clamp(0.05,16.);
        if opts.cover {zoom=zoom.max(min_zoom).min(16.);}
        let (px,py)=self.project(sample,zoom);
        let (ax,ay)=self.project(anchor,zoom);
        let mut x=f64::from(opts.focus_x)-0.5-if opts.follow_x {px}else{ax};
        let mut y=f64::from(opts.focus_y)-0.5-if opts.follow_y {py}else{ay};
        if opts.cover {
            let lx=x*cos+y*sin/self.aspect;
            let ly=-x*sin*self.aspect+y*cos;
            let max_x=(self.fit_w*zoom/2.-req_x).max(0.);
            let max_y=(self.fit_h*zoom/2.-req_y).max(0.);
            let lx=lx.clamp(-max_x,max_x);let ly=ly.clamp(-max_y,max_y);
            x=lx*cos-ly*sin/self.aspect;y=lx*sin*self.aspect+ly*cos;
        }
        (x.clamp(-8.,8.),y.clamp(-8.,8.),zoom)
    }
}

/// The raw reference and a cropped/flipped counterpart for the live
/// camera preview. The output's static rotation and placement are UI geometry.
struct DecodedPreview { source:Frame, cropped:Frame, at:f64 }
fn preview_at(path:&str,size:(u32,u32),at:f64,map:CameraMap)->Result<DecodedPreview,String> {
    let mut decoder=open_at(path,size,2560,at)?;
    let (at,source)=read_anchor(&mut decoder,at,&||Ok(()))?;
    let (w,h)=(source.width(),source.height());
    let raw=image::RgbaImage::from_raw(w,h,source.pixels().to_vec())
        .ok_or_else(||"Formato de fotograma no compatible.".to_owned())?;
    let x=((map.left*f64::from(w)).round() as u32).min(w-1);
    let y=((map.top*f64::from(h)).round() as u32).min(h-1);
    let cw=((map.crop_w*f64::from(w)).round() as u32).clamp(1,w-x);
    let ch=((map.crop_h*f64::from(h)).round() as u32).clamp(1,h-y);
    let mut cropped=image::imageops::crop_imm(&raw,x,y,cw,ch).to_image();
    if map.flip_x<0. {image::imageops::flip_horizontal_in_place(&mut cropped);}
    if map.flip_y<0. {image::imageops::flip_vertical_in_place(&mut cropped);}
    let cropped=Frame::from_rgba(cw,ch,cropped.into_raw()).ok_or("No se pudo preparar el recorte.")?;
    Ok(DecodedPreview{source,cropped,at})
}

pub(super) struct TrackSetup {
    id:String, original:Item, path:String, size:(u32,u32), output:(u32,u32), map:CameraMap,
    full_from:f64, speed:f64, duration:f64, loaded_source:f64,
    source:slint::Image, cropped:slint::Image, token:i32, loading:bool,
    status:String, progress:f32, result:Option<TrackResult>, options:ShisTrackOptions,
    review_smoothing:f32, has_keys:bool,
}
fn initial_options(prefs:&crate::prefs::ShisTrackingPrefs, zoom:f64)->ShisTrackOptions {
    ShisTrackOptions {
        target_u:0.5,target_v:0.5,half_x:0.,half_y:0.,zoom:zoom.clamp(0.05,16.) as f32,
        focus_x:prefs.focus_x.clamp(0.0,1.0),focus_y:prefs.focus_y.clamp(0.0,1.0),
        smoothing:prefs.smoothing.clamp(0.,100.),precision:prefs.precision.clamp(0,4),
        search:prefs.search.clamp(0.,100.),confidence:prefs.confidence.clamp(0.,100.),
        recovery:prefs.recovery.clamp(0.15,2.0),range:prefs.range.clamp(0,2),
        adapt_size:prefs.adapt_size,auto_zoom:prefs.auto_zoom,cover:prefs.cover,
        follow_x:prefs.follow_x,follow_y:prefs.follow_y,replace_keys:false,
    }
}
fn has_camera_keys(clip:&Item)->bool {
    [&clip.picture.offset_x,&clip.picture.offset_y,&clip.picture.scale].iter().any(|v|!v.keys.is_empty())
}
fn valid_options(opts:&ShisTrackOptions)->bool {
    [opts.target_u,opts.target_v,opts.half_x,opts.half_y,opts.zoom,opts.focus_x,opts.focus_y,
        opts.smoothing,opts.search,opts.confidence,opts.recovery].iter().all(|v|v.is_finite())
    && opts.half_x>0. && opts.half_y>0. && (0.05..=16.).contains(&opts.zoom)
    && (0.0..=1.0).contains(&opts.focus_x) && (0.0..=1.0).contains(&opts.focus_y)
    && (opts.follow_x || opts.follow_y)
}


impl Studio {
    pub(super) fn shis_can_track(&self,clip:&Item)->bool {
        self.kind(clip)==Kind::Video && !self.lane_locked(clip.lane)
            && doc_view::constant_speed(clip).is_some() && doc_view::speed(clip)>0.0
            && clip.picture.stabilize.is_none()
            && clip.picture.motion.enter.is_none() && clip.picture.motion.exit.is_none() && clip.picture.motion.repeat.is_none()
            && [&clip.picture.rotation,&clip.picture.stretch_x,&clip.picture.stretch_y]
                .iter().all(|v|v.keys.is_empty())
    }

    pub(super) fn shis_start_track(&mut self,id:&str) {
        if self.shis_track_job.is_some() {self.notify("Hay un seguimiento en curso. Cancélalo primero.",true);return;}
        self.flush_commit();
        let Some(clip)=self.clip(id).cloned() else{return;};
        if self.clip_locked(id,clip.lane) || !self.shis_can_track(&clip) {
            self.notify("Selecciona un video desbloqueado, con velocidad constante hacia delante, sin estabilización ni rotación o estiramiento animados. Las claves de posición y zoom pueden reemplazarse en el configurador.",true);return;
        }
        let Some(media)=doc_view::media_of(self.committed(),&clip).cloned() else{return;};
        let Some(size)=media.size else {self.notify("No se conocen las dimensiones del video.",true);return;};
        let size=(size.width.get(),size.height.get());
        let (ow,oh)=self.output_size();
        let output=(ow.max(1) as u32,oh.max(1) as u32);
        let map=CameraMap::new(&clip,size,output);
        let (start,duration,full_from,speed)=(doc_view::start_s(&clip),doc_view::len_s(&clip),doc_view::in_point_s(&clip),doc_view::speed(&clip));
        let relative=if f64::from(self.playhead)>=start && f64::from(self.playhead)<start+duration {
            f64::from(self.playhead)-start
        } else { (duration*0.5).min(1.0) };
        let zoom=doc_view::value_at(&clip.picture.scale,doc_view::content_at(&clip,doc_view::tick(start+relative)));
        let options=initial_options(&self.prefs.shis_tracking,zoom);
        let has_keys=has_camera_keys(&clip);
        self.cancel_colour_pick();self.pause();self.end_hover();self.end_audition();
        self.crop_mode=None;self.selection=vec![id.to_owned()];self.transition_selected=None;
        self.gesture=Gesture::None;self.stage_guides.clear();
        self.shis_track_setup=Some(TrackSetup{
            id:id.to_owned(),original:clip,path:media.path,size,output,map,full_from,speed,duration,
            loaded_source:full_from+relative*speed,source:slint::Image::default(),cropped:slint::Image::default(),
            token:self.shis_track_token,loading:false,status:"Cargando fotograma…".into(),progress:0.,
            result:None,review_smoothing:options.smoothing,options,has_keys,
        });
        self.shis_track_frame(relative as f32);
    }

    pub(crate) fn shis_track_frame(&mut self,seconds:f32) {
        if self.shis_track_job.is_some() || !seconds.is_finite(){return;}
        let Some(setup)=self.shis_track_setup.as_mut() else{return;};
        if setup.loading{return;}
        let relative=f64::from(seconds).clamp(0.,(setup.duration-0.04).max(0.));
        let source=setup.full_from+relative*setup.speed;
        self.shis_track_token=self.shis_track_token.wrapping_add(1);
        let token=self.shis_track_token;setup.token=token;setup.loading=true;setup.status="Cargando fotograma…".into();
        let path=setup.path.clone();let size=setup.size;let map=setup.map;
        spawn_in_project(move||preview_at(&path,size,source,map),move|studio,_,_,out|{
            let Some(s)=studio.shis_track_setup.as_mut().filter(|s|s.token==token) else{return;};
            s.loading=false;
            match out {
                Ok(p)=>{s.loaded_source=p.at;s.source=image_of(&p.source);s.cropped=image_of(&p.cropped);
                    s.status=if s.result.is_some(){"Resultado: ajusta encuadre y suavidad o revisa otro momento.".into()}else{"Arrastra un cuadro alrededor del objetivo.".into()};},
                Err(e)=>{s.status=format!("No se pudo cargar el fotograma: {e}");}
            }
        });
    }

    pub(crate) fn shis_track_analyse(&mut self,opts:ShisTrackOptions) {
        if self.shis_track_job.is_some(){return;}
        let Some(s)=self.shis_track_setup.as_ref() else{return;};
        if s.loading || s.source.size().width==0{return;}
        let error=if !valid_options(&opts) {
            Some("Selecciona un objetivo y al menos un eje de seguimiento.")
        } else if f64::from(opts.target_u)<s.map.left || f64::from(opts.target_u)>s.map.left+s.map.crop_w
            || f64::from(opts.target_v)<s.map.top || f64::from(opts.target_v)>s.map.top+s.map.crop_h {
            Some("El centro del objetivo queda fuera del recorte del clip.")
        } else if s.has_keys && !opts.replace_keys {
            Some("Confirma el reemplazo de las claves de posición y zoom.")
        } else if self.clip(&s.id)!=Some(&s.original) || self.clip_locked(&s.id,s.original.lane) {
            Some("El clip cambió o fue bloqueado. Abre el seguimiento de nuevo.")
        } else {None};
        if let Some(error)=error{
            if let Some(s)=self.shis_track_setup.as_mut(){s.status=error.into();}return;
        }
        let mut from=s.full_from;let mut to=from+s.duration*s.speed;
        let anchor=s.loaded_source.clamp(from,to);
        if opts.range==1{from=anchor;}else if opts.range==2{to=anchor;}
        let request=TrackRequest{
            path:s.path.clone(),size:s.size,from,anchor,to,
            center:[f64::from(opts.target_u),f64::from(opts.target_v)],
            half:[f64::from(opts.half_x).clamp(0.0001,0.29),f64::from(opts.half_y).clamp(0.0001,0.29)],
            config:AnalysisConfig::from(&opts),
        };
        let token=s.token;
        let cancelled=Arc::new(AtomicBool::new(false));self.shis_track_job=Some(cancelled.clone());
        if let Some(s)=self.shis_track_setup.as_mut(){s.review_smoothing=opts.smoothing;s.options=opts;s.progress=0.;s.result=None;s.status="Analizando 0%…".into();}
        let epoch=crate::host::project_epoch();
        spawn_long_in_project(move||{
            let result=track(&request,&cancelled,&mut |fraction|{
                on_ui_in_project(epoch,move|studio,_,_|{
                    if studio.shis_track_job.as_ref().is_some_and(|job|!job.load(Ordering::Relaxed)){
                        if let Some(s)=studio.shis_track_setup.as_mut().filter(|s|s.token==token){
                            s.progress=fraction;s.status=format!("Analizando {}%…",(fraction*100.).round() as i32);
                        }
                    }
                });
            });
            (cancelled,result)
        },move|studio,_,_,(cancelled,result)|{
            studio.shis_track_job=None;
            let Some(s)=studio.shis_track_setup.as_mut().filter(|s|s.token==token) else{return;};
            if cancelled.load(Ordering::Relaxed){s.status="Análisis cancelado. Puedes cambiar el objetivo o intentarlo otra vez.".into();s.progress=0.;return;}
            match result {
                Ok(r)=>{s.progress=1.;s.status=if r.lost_at.is_some(){format!("Seguimiento parcial: se perdió el objetivo ({} muestras dudosas). Revisa el intervalo.",r.missed)}else if r.missed>0{format!("Análisis listo. {} muestras dudosas se interpolaron; revisa los saltos antes de aplicar.",r.missed)}else{"Análisis listo. Todas las muestras fueron aceptadas; revisa el encuadre.".into()};s.result=Some(r);}
                Err(e)=>{s.progress=0.;s.status=format!("No se pudo seguir el objetivo: {e}");}
            }
        });
    }

    pub(crate) fn shis_track_smooth(&mut self,v:f32) {
        if v.is_finite(){if let Some(s)=self.shis_track_setup.as_mut(){s.review_smoothing=v.clamp(0.,100.);}}
    }
    pub(crate) fn shis_track_control(&mut self,action:&str) {
        match action {
            "close"=>{self.shis_cancel_track();}
            "cancel-analysis"=>{if let Some(job)=&self.shis_track_job{job.store(true,Ordering::Relaxed);}if let Some(s)=self.shis_track_setup.as_mut(){s.status="Cancelando…".into();}}
            "reset"=>{if self.shis_track_job.is_none(){if let Some(s)=self.shis_track_setup.as_mut(){s.result=None;s.progress=0.;s.status="Selecciona otro objetivo.".into();}}}
            _=>{}
        }
    }
    pub(super) fn shis_cancel_track(&mut self)->bool {
        let was=self.shis_track_setup.take().is_some();
        if let Some(job)=&self.shis_track_job{job.store(true,Ordering::Relaxed);return true;}
        was
    }

    pub(crate) fn publish_shis_tracking(&self,app:&App) {
        let editor=app.global::<Editor>();
        let Some(s)=&self.shis_track_setup else{editor.set_shis_track_data(ShisTrackData::default());return;};
        let review=s.result.as_ref().map(|r|sample_at(r,s.loaded_source,s.review_smoothing));
        let anchor=s.result.as_ref().map(|r|&r.anchor);
        let offset=|at:f64|((at-s.full_from)/s.speed).clamp(0.,s.duration) as f32;
        let (covered_from,covered_to)=s.result.as_ref().map_or((0.,0.),|r|(offset(r.samples[0].at),offset(r.samples[r.samples.len()-1].at)));
        let mut defaults=s.options.clone();defaults.smoothing=s.review_smoothing;
        editor.set_shis_track_data(ShisTrackData{
            open:true,loading:s.loading,busy:self.shis_track_job.is_some(),ready:s.result.is_some(),
            name:s.original.name.as_str().into(),status:s.status.as_str().into(),progress:s.progress,token:s.token,
            source:s.source.clone(),cropped:s.cropped.clone(), source_width:s.size.0 as i32,source_height:s.size.1 as i32,
            output_width:s.output.0 as i32,output_height:s.output.1 as i32,
            fit_w:s.map.fit_w as f32,fit_h:s.map.fit_h as f32,crop_left:s.map.left as f32,crop_top:s.map.top as f32,
            crop_w:s.map.crop_w as f32,crop_h:s.map.crop_h as f32,rotation:s.map.rotation as f32,flip_x:s.map.flip_x as f32,flip_y:s.map.flip_y as f32,
            duration:s.duration as f32,loaded_time:offset(s.loaded_source),has_keys:s.has_keys,
            anchor_u:anchor.map_or(0.5,|a|a.u as f32),anchor_v:anchor.map_or(0.5,|a|a.v as f32),
            review_u:review.as_ref().map_or(0.5,|a|a.u as f32),review_v:review.as_ref().map_or(0.5,|a|a.v as f32),
            review_size:review.as_ref().map_or(1.,|a|a.size as f32),
            result_half_x:s.options.half_x,result_half_y:s.options.half_y,
            samples:s.result.as_ref().map_or(0,|r|r.samples.len() as i32),
            partial:s.result.as_ref().is_some_and(|r|r.lost_at.is_some()),covered_from,covered_to,defaults,
        });
    }

    pub(crate) fn shis_track_apply(&mut self,opts:ShisTrackOptions) {
        if self.shis_track_job.is_some(){return;}
        let Some(s)=self.shis_track_setup.as_ref() else{return;};
        let Some(result)=s.result.as_ref() else{return;};
        if !valid_options(&opts) || s.has_keys&&!opts.replace_keys || self.clip(&s.id)!=Some(&s.original)
            || self.clip_locked(&s.id,s.original.lane) {
            if let Some(s)=self.shis_track_setup.as_mut(){s.status="El clip cambió, está bloqueado o las opciones ya no son válidas.".into();}return;
        }
        let id=s.id.clone();let original=s.original.clone();
        let Some(item)=doc_view::parse::<ItemId>(&id) else{return;};
        let start=doc_view::start_s(&original);
        let from=s.full_from;let speed=s.speed;
        let anchor= result.anchor.clone();
        let partial=result.lost_at.is_some();
        let count=result.samples.len();
        let mut commands=Vec::with_capacity(count*3+4);
        for (property,animated) in [(KeyProperty::OffsetX,&original.picture.offset_x),(KeyProperty::OffsetY,&original.picture.offset_y),(KeyProperty::Scale,&original.picture.scale)] {
            if !animated.keys.is_empty(){commands.push(Command::ClearClipKeys{item,property});}
        }
        let (x,y,z)=s.map.camera(&anchor,&anchor,&opts);
        commands.push(Command::SetClipTransform{item,offset_x:Some(x),offset_y:Some(y),scale:Some(z),rotation:None,stretch_x:None,stretch_y:None});
        for i in 0..count{
            let sample=smooth_one(result,i,opts.smoothing);
            let time=start+((sample.at-from)/speed).clamp(0.,doc_view::len_s(&original));
            let at=doc_view::content_at(&original,doc_view::tick(time));
            let (x,y,z)=s.map.camera(&anchor,&sample,&opts);
            for (property,value) in [(KeyProperty::OffsetX,x),(KeyProperty::OffsetY,y)]{
                commands.push(Command::SetClipKey{item,property,at,value,ease:model::Ease::LINEAR});
            }
            if opts.auto_zoom {commands.push(Command::SetClipKey{item,property:KeyProperty::Scale,at,value:z,ease:model::Ease::LINEAR});}
        }
        self.apply(Command::Batch{commands});
        if !self.clip(&id).is_some_and(|clip|!clip.picture.offset_x.keys.is_empty()&&!clip.picture.offset_y.keys.is_empty()){
            if let Some(s)=self.shis_track_setup.as_mut(){s.status="No se pudieron guardar las claves de seguimiento.".into();}return;
        }
        self.prefs.shis_tracking=crate::prefs::ShisTrackingPrefs{
            precision:opts.precision,smoothing:opts.smoothing,search:opts.search,confidence:opts.confidence,recovery:opts.recovery,
            range:opts.range,adapt_size:opts.adapt_size,auto_zoom:opts.auto_zoom,cover:opts.cover,focus_x:opts.focus_x,focus_y:opts.focus_y,
            follow_x:opts.follow_x,follow_y:opts.follow_y,
        };
        self.prefs.save(&self.host.dirs);
        self.shis_track_setup=None;self.selection=vec![id];self.seek((start+(anchor.at-from)/speed) as f32);
        self.notify(if partial{"Seguimiento parcial aplicado. Ctrl+Z permite deshacerlo."}else{"Seguimiento aplicado. Puedes editar las claves o deshacerlo con Ctrl+Z."},partial);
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
    fn tracks_a_small_translated_patch() {
        let a=picture(40,35);let b=picture(47,39);
        let look=Appearance::new(&a,(40.,35.),(9.,8.)).unwrap();
        let (p,_)=look.locate(&b,(45.,37.),(9.,8.),10,true,0.6).unwrap();
        assert!(dist(p,(47.,39.))<1.1,"{p:?}");
        assert!(look.locate(&Gray::filled(120,90,18.),(47.,39.),(9.,8.),10,false,0.6).is_none());
    }
    #[test]
    fn reframe_matches_the_target_and_respects_cover() {
        let map=CameraMap{fit_w:1.,fit_h:0.32,aspect:0.5625,rotation:0.,left:0.,top:0.,crop_w:1.,crop_h:1.,flip_x:1.,flip_y:1.};
        let a=Sample{at:0.,u:0.6,v:0.4,size:1.};
        let b=Sample{at:1.,u:0.7,v:0.5,size:1.};
        let mut opts=initial_options(&crate::prefs::ShisTrackingPrefs::default(),2.);
        opts.focus_x=0.5;opts.focus_y=0.5;
        let (x,y,z)=map.camera(&a,&b,&opts);
        assert!((x+0.4).abs()<1e-6 && y.abs()<1e-6 && (z-2.).abs()<1e-6);
        opts.cover=true;
        let (_,_,z)=map.camera(&a,&b,&opts);
        assert!(z>=3.125);
    }
}
