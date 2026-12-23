// SPDX-License-Identifier: AGPL-3.0-or-later
//! Local RGB multiscale tracker adapted from the creator's Shis Focus 0.5.
//! Original and slowly adapted templates both participate in every match.
//! No model download or inference; the decoder provides native source pixels.

#[derive(Clone, Copy, Debug)]
struct Hit { x:i32,y:i32,w:i32,h:i32,error:f32,cost:f32 }
impl Hit { fn center(self)->(f32,f32){(self.x as f32+self.w as f32*0.5,self.y as f32+self.h as f32*0.5)} }
fn distance(a:(f32,f32),b:(f32,f32))->f32{(a.0-b.0).hypot(a.1-b.1)}
struct Grid { w:i32,h:i32, offsets:Vec<usize> }
pub(super) struct PrecisionTracker {
    width:i32,height:i32, stride:usize, initial:(i32,i32), current:Hit,
    uv:Vec<(f32,f32)>, original:Vec<[f32;3]>, adaptive:Vec<[f32;3]>,
    probes:Vec<usize>, velocity:(f32,f32), misses:u32,
}
impl PrecisionTracker {
    pub(super) fn new(rgb:&[u8],w:usize,h:usize,center:(f32,f32),half:(f32,f32))->Option<Self>{
        if w<4||h<4||rgb.len()!=w*h*4{return None;}
        let (width,height)=(w as i32,h as i32);
        let (bw,bh)=((half.0*2.).round().clamp(4.,width as f32) as i32,(half.1*2.).round().clamp(4.,height as f32) as i32);
        let x=(center.0-bw as f32*0.5).round().clamp(0.,(width-bw) as f32) as i32;
        let y=(center.1-bh as f32*0.5).round().clamp(0.,(height-bh) as f32) as i32;
        let (nx,ny)=(bw.min(10),bh.min(10));
        let mut uv=Vec::new();
        for j in 0..ny{for i in 0..nx{uv.push(((i as f32+0.5)/nx as f32,(j as f32+0.5)/ny as f32));}}
        let mut probes=Vec::new();
        let (px,py)=(nx.min(4),ny.min(4));
        for j in 0..py{for i in 0..px{probes.push((((j*2+1)*ny/(2*py))*nx+(i*2+1)*nx/(2*px)) as usize);}}
        let current=Hit{x,y,w:bw,h:bh,error:0.,cost:0.};
        let mut s=Self{width,height,stride:w*4,initial:(bw,bh),current,uv,original:vec![],adaptive:vec![],probes,velocity:(0.,0.),misses:0};
        let grid=s.grid(1.0);let origin=y as usize*s.stride+x as usize*4;
        s.original=grid.offsets.iter().map(|&i|[rgb[origin+i] as f32,rgb[origin+i+1] as f32,rgb[origin+i+2] as f32]).collect();
        s.adaptive=s.original.clone();Some(s)
    }
    pub(super) fn center(&self)->(f32,f32){self.current.center()}
    fn grid(&self,scale:f32)->Grid{
        let w=(self.initial.0 as f32*scale).round().clamp(4.,self.width as f32) as i32;
        let h=(self.initial.1 as f32*scale).round().clamp(4.,self.height as f32) as i32;
        let offsets=self.uv.iter().map(|&(u,v)|((v*h as f32) as usize)*self.stride+((u*w as f32) as usize)*4).collect();
        Grid{w,h,offsets}
    }
    #[inline]
    fn metric(&self,rgb:&[u8],origin:usize,g:&Grid,coarse:bool)->f32{
        let count=if coarse{self.probes.len()}else{self.uv.len()};
        let mut sum=0.;
        for z in 0..count{
            let k=if coarse{self.probes[z]}else{z};
            let i=origin+g.offsets[k];
            for c in 0..3{let v=rgb[i+c] as f32;sum+=(v-self.adaptive[k][c]).abs()*0.65+(v-self.original[k][c]).abs()*0.35;}
        }
        sum/(count*3) as f32
    }
    #[inline]
    fn evaluate(&self,rgb:&[u8],x:i32,y:i32,g:&Grid,p:(f32,f32),coarse:bool)->Hit{
        let error=self.metric(rgb,y as usize*self.stride+x as usize*4,g,coarse);
        let shape=(g.w as f32/self.current.w as f32).ln().abs()+(g.h as f32/self.current.h as f32).ln().abs();
        let cost=error+0.035*distance((x as f32+g.w as f32*0.5,y as f32+g.h as f32*0.5),p)+shape*3.5;
        Hit{x,y,w:g.w,h:g.h,error,cost}
    }
    fn keep(list:&mut Vec<Hit>,a:Hit,sep:f32,max:usize){
        if let Some(i)=list.iter().position(|b|distance(a.center(),b.center())<sep){
            if list[i].cost<=a.cost{return;}
            list[i]=a;
        }else{
            if list.len()>=max&&a.cost>=list[max-1].cost{return;}
            list.push(a);
        }
        list.sort_by(|a,b|a.cost.total_cmp(&b.cost));list.truncate(max);
    }
    fn lost(&mut self)->Option<((f32,f32),f32)>{
        self.misses=self.misses.saturating_add(1);self.velocity.0*=0.35;self.velocity.1*=0.35;None
    }
    pub(super) fn locate(&mut self,rgb:&[u8],radius:i32,confidence:f32,adapt:bool)->Option<((f32,f32),f32)>{
        if rgb.len()!=self.stride*self.height as usize{return self.lost();}
        let center=self.current.center();
        let p=((center.0+self.velocity.0*0.85).clamp(0.,self.width as f32-1.),(center.1+self.velocity.1*0.85).clamp(0.,self.height as f32-1.));
        let reach=(radius.max(12)+(self.misses*9).min(100) as i32+(self.velocity.0.abs()+self.velocity.1.abs()).min(32.) as i32).min(210);
        let current=self.current.w as f32/self.initial.0 as f32;
        let g=self.grid(current);
        let step=if g.w.min(g.h)<=10{if reach>70{2}else{1}}else if g.w.min(g.h)<=18{2}else{3};
        let x0=((p.0-g.w as f32*0.5).floor() as i32-reach).max(0);let x1=((p.0-g.w as f32*0.5).ceil() as i32+reach).min(self.width-g.w);
        let y0=((p.1-g.h as f32*0.5).floor() as i32-reach).max(0);let y1=((p.1-g.h as f32*0.5).ceil() as i32+reach).min(self.height-g.h);
        let sep=(g.w.min(g.h) as f32*0.55).max(3.);
        let mut coarse=Vec::new();
        for y in (y0..=y1).step_by(step){for x in (x0..=x1).step_by(step){let a=self.evaluate(rgb,x,y,&g,p,true);Self::keep(&mut coarse,a,sep,8);}}
        if coarse.is_empty(){return self.lost();}
        let mut grids:Vec<Grid>=vec![];
        for scale in if adapt{&[1.0f32,0.82,0.92,1.08,1.22][..]}else{&[1.0f32][..]}{
            let g=self.grid((current* *scale).clamp(0.5,2.0));
            if !grids.iter().any(|q|q.w==g.w&&q.h==g.h){grids.push(g);}
        }
        let mut candidates=Vec::new();
        let refine=(step as i32+1).max(2);
        for m in coarse{for g in &grids{
            let m=m.center();let bx=(m.0-g.w as f32*0.5).round() as i32;let by=(m.1-g.h as f32*0.5).round() as i32;
            for y in (by-refine).max(0)..=(by+refine).min(self.height-g.h){for x in (bx-refine).max(0)..=(bx+refine).min(self.width-g.w){
                Self::keep(&mut candidates,self.evaluate(rgb,x,y,g,p,false),sep,6);
            }}
        }}
        let Some(best)=candidates.first().copied() else{return self.lost();};
        let gap=candidates.get(1).map_or(100.,|q|q.error-best.error);
        let threshold=(if self.misses>0{30.}else{36.})-confidence.clamp(0.,1.)*5.;
        if best.error>threshold||(gap<1.5&&best.error>11.)||(self.misses>1&&gap<3.&&best.error>7.){return self.lost();}
        let next=best.center();self.velocity=(self.velocity.0*0.45+(next.0-center.0)*0.55,self.velocity.1*0.45+(next.1-center.1)*0.55);
        self.current=best;self.misses=0;
        if best.error<17.&&gap>3.{
            let g=self.grid(best.w as f32/self.initial.0 as f32);let origin=best.y as usize*self.stride+best.x as usize*4;
            for (i,&off) in g.offsets.iter().enumerate(){for c in 0..3{self.adaptive[i][c]=self.adaptive[i][c]*0.96+rgb[origin+off+c] as f32*0.04;}}
        }
        let size=(best.w as f32/self.initial.0 as f32*best.h as f32/self.initial.1 as f32).sqrt();
        Some((next,size))
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    fn scene(x:usize,y:usize,show:bool)->Vec<u8>{
        let mut rgba=vec![0;180*100*4];
        for j in 0..100{for i in 0..180{let v=32+((i*7+j*11)%24) as u8;let k=(j*180+i)*4;rgba[k..k+4].copy_from_slice(&[v,v+9,v,255]);}}
        if show{for j in 0..6{for i in 0..6{let a=if (i<3)==(j<3){[242,205,45,255]}else{[92,125,210,255]};let k=((y+j)*180+x+i)*4;rgba[k..k+4].copy_from_slice(&a);}}}
        for j in 20..26{for i in 130..136{let k=(j*180+i)*4;rgba[k..k+4].copy_from_slice(&[225,190,45,255]);}}
        rgba
    }
    #[test]fn tiny_target_and_recovery(){
        let mut t=PrecisionTracker::new(&scene(30,30,true),180,100,(33.,33.),(3.,3.)).unwrap();
        for i in 1..=12{let (p,_)=t.locate(&scene(30+3*i,30+i,true),25,0.6,true).unwrap();assert!(distance(p,(33.+3.*i as f32,33.+i as f32))<=1.5,"{p:?}");}
        for _ in 0..3{assert!(t.locate(&scene(0,0,false),25,0.6,true).is_none());}
        let (p,_)=t.locate(&scene(76,45,true),25,0.6,true).unwrap();assert!(distance(p,(79.,48.))<=1.5);
    }
}
