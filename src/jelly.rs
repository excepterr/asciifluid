use crate::grid::Grid;

struct Chunk {
    x: f32, y: f32, vx: f32, vy: f32,
    rot: f32, vr: f32, life: f32, max: f32, r: f32,
    patch: [f32; 49],
}
pub struct Jelly {
    pub jx: Vec<f32>, pub jy: Vec<f32>, jvx: Vec<f32>, jvy: Vec<f32>,
    pub hole: Vec<f32>, chunks: Vec<Chunk>,
}
impl Jelly {
    pub fn new(g: &Grid) -> Self {
        Self {
            jx: vec![0.0; g.size], jy: vec![0.0; g.size],
            jvx: vec![0.0; g.size], jvy: vec![0.0; g.size],
            hole: vec![0.0; g.size], chunks: Vec::new(),
        }
    }
    pub fn impact(&mut self, g: &Grid, x: f32, y: f32, nx: f32, ny: f32, fvx: f32, fvy: f32, imp: f32, src: &[f32], h: f32) {
        let xi = x as i32; let yi = y as i32;
        for dy in -3..=3 { for dx in -3..=3 {
            let px = xi+dx; let py = yi+dy;
            if px<1||px>g.gw as i32||py<1||py>g.gh as i32 { continue; }
            let fall = (1.0 - ((dx*dx+dy*dy) as f32)/10.0).max(0.0);
            if fall <= 0.0 { continue; }
            let k = g.ix(px as usize, py as usize);
            self.jvx[k] += (-nx*imp*6.0 + fvx*0.10)*fall;
            self.jvy[k] += (-ny*imp*6.0 + fvy*0.10)*fall;
        } }
        if imp > 1.2 {
            for dy in -2..=2 { for dx in -2..=2 {
                let px = xi+dx; let py = yi+dy;
                if px<1||px>g.gw as i32||py<1||py>g.gh as i32 { continue; }
                let gg = (-((dx*dx+dy*dy) as f32)/3.0).exp();
                let k = g.ix(px as usize, py as usize);
                self.hole[k] = (self.hole[k] + gg*0.5*(imp.min(3.0)/3.0)).min(1.0);
            } }
            if h < 0.10 && self.chunks.len() < 48 {
                let mut patch = [0.0f32; 49];
                for py in 0..7 { for px in 0..7 {
                    let sx = xi+px as i32-3; let sy = yi+py as i32-3;
                    patch[py*7+px] = if sx>=1&&sx<=g.gw as i32&&sy>=1&&sy<=g.gh as i32 { src[g.ix(sx as usize, sy as usize)] } else { 0.0 };
                } }
                let sp = 10.0 + imp*5.0;
                self.chunks.push(Chunk {
                    x, y, vx: nx*sp+fvx*0.35, vy: ny*sp+fvy*0.35,
                    rot: 0.0, vr: (h*37.0).fract()*6.0-3.0,
                    life: 1.6, max: 1.6, r: 3.5, patch,
                });
            }
        }
    }
    pub fn update(&mut self, g: &Grid, dt: f32) {
        for j in 2..g.gh { for i in 2..g.gw {
            let k = g.ix(i,j);
            let lx = self.jx[k-1]+self.jx[k+1]+self.jx[k-g.sw]+self.jx[k+g.sw]-4.0*self.jx[k];
            let ly = self.jy[k-1]+self.jy[k+1]+self.jy[k-g.sw]+self.jy[k+g.sw]-4.0*self.jy[k];
            self.jvx[k] = (self.jvx[k] + (-60.0*self.jx[k] + 140.0*lx)*dt)*0.90;
            self.jvy[k] = (self.jvy[k] + (-60.0*self.jy[k] + 140.0*ly)*dt)*0.90;
        } }
        for j in 1..=g.gh { for i in 1..=g.gw {
            let k = g.ix(i,j);
            self.jx[k] = (self.jx[k]+self.jvx[k]*dt).clamp(-7.0,7.0);
            self.jy[k] = (self.jy[k]+self.jvy[k]*dt).clamp(-7.0,7.0);
            self.hole[k] *= 0.94;
        } }
        for c in &mut self.chunks {
            c.x += c.vx*dt; c.y += c.vy*dt;
            c.vx *= 0.965; c.vy = c.vy*0.965 + 10.0*dt;
            c.rot += c.vr*dt; c.life -= dt;
        }
        self.chunks.retain(|c| c.life > 0.0);
    }
    pub fn render(&self, g: &Grid, cbuf: &mut [f32]) {
        cbuf.fill(0.0);
        for c in &self.chunks {
            let t = c.life/c.max;
            let sc = 0.6+0.4*t;
            let rad = c.r*sc+1.0;
            let ri = rad.ceil() as i32;
            let cx = c.x.round() as i32; let cy = c.y.round() as i32;
            let ca = c.rot.cos(); let sa = c.rot.sin();
            for y in (cy-ri).max(1)..=(cy+ri).min(g.gh as i32) {
                for x in (cx-ri).max(1)..=(cx+ri).min(g.gw as i32) {
                    let dx = (x-cx) as f32; let dy = (y-cy) as f32;
                    let lx = (dx*ca+dy*sa)/sc;
                    let ly = (-dx*sa+dy*ca)/sc;
                    let u = lx+3.0; let v = ly+3.0;
                    if u<0.0||u>6.0||v<0.0||v>6.0 { continue; }
                    let d = (dx*dx+dy*dy).sqrt();
                    let edge = (1.0-d/rad).clamp(0.0,1.0);
                    let u0 = u.floor() as usize; let v0 = v.floor() as usize;
                    let u1 = (u0+1).min(6); let v1 = (v0+1).min(6);
                    let tu = u-u0 as f32; let tv = v-v0 as f32;
                    let val = (c.patch[v0*7+u0]*(1.0-tu)+c.patch[v0*7+u1]*tu)*(1.0-tv)
                            + (c.patch[v1*7+u0]*(1.0-tu)+c.patch[v1*7+u1]*tu)*tv;
                    cbuf[g.ix(x as usize, y as usize)] += val*edge*t.powf(0.7);
                }
            }
        }
    }
}
