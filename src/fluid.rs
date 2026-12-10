use crate::grid::Grid;
use crate::jelly::Jelly;

pub const VORT: f32 = 16.0;
pub const BUOY: f32 = 6.0;
pub const DIFF: f32 = 0.8;
pub const DECAY: f32 = 0.990;
pub const FADE: f32 = 0.0010;
pub const DMAX: f32 = 1.8;
pub const EMIT: f32 = 22.0;
pub const RAD: f32 = 8.0;
pub const DAMP: f32 = 0.995;
pub const COUPLE: f32 = 0.9;
pub const DT: f32 = 1.0 / 60.0;

fn hash01(x: u32, y: u32, f: u32) -> f32 {
    let mut h = x.wrapping_mul(374761393) ^ y.wrapping_mul(668265263) ^ f.wrapping_mul(2246822519);
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    h ^= h >> 16;
    (h & 0xFFFF) as f32 / 65535.0
}

fn set_bnd(g: &Grid, b: i32, x: &mut [f32]) {
    for i in 1..=g.gw {
        x[g.ix(i,0)] = if b==2 { -x[g.ix(i,1)] } else { x[g.ix(i,1)] };
        x[g.ix(i,g.gh+1)] = if b==2 { -x[g.ix(i,g.gh)] } else { x[g.ix(i,g.gh)] };
    }
    for j in 1..=g.gh {
        x[g.ix(0,j)] = if b==1 { -x[g.ix(1,j)] } else { x[g.ix(1,j)] };
        x[g.ix(g.gw+1,j)] = if b==1 { -x[g.ix(g.gw,j)] } else { x[g.ix(g.gw,j)] };
    }
    x[g.ix(0,0)] = 0.5*(x[g.ix(1,0)]+x[g.ix(0,1)]);
    x[g.ix(0,g.gh+1)] = 0.5*(x[g.ix(1,g.gh+1)]+x[g.ix(0,g.gh)]);
    x[g.ix(g.gw+1,0)] = 0.5*(x[g.ix(g.gw,0)]+x[g.ix(g.gw+1,1)]);
    x[g.ix(g.gw+1,g.gh+1)] = 0.5*(x[g.ix(g.gw,g.gh+1)]+x[g.ix(g.gw+1,g.gh)]);
}
fn lin_solve(g: &Grid, b: i32, x: &mut [f32], x0: &[f32], a: f32, c: f32, iters: usize) {
    let inv = 1.0/c;
    for _ in 0..iters {
        for j in 1..=g.gh { for i in 1..=g.gw {
            let k = g.ix(i,j);
            x[k] = (x0[k] + a*(x[k-1]+x[k+1]+x[k-g.sw]+x[k+g.sw]))*inv;
        } }
        set_bnd(g, b, x);
    }
}
fn advect(g: &Grid, b: i32, d: &mut [f32], d0: &[f32], u: &[f32], v: &[f32]) {
    for j in 1..=g.gh { for i in 1..=g.gw {
        let k = g.ix(i,j);
        let x = (i as f32 - DT*u[k]).clamp(0.5, g.gw as f32+0.5);
        let y = (j as f32 - DT*v[k]).clamp(0.5, g.gh as f32+0.5);
        let i0 = x as usize; let j0 = y as usize;
        let s1 = x-i0 as f32; let s0 = 1.0-s1;
        let t1 = y-j0 as f32; let t0 = 1.0-t1;
        d[k] = s0*(t0*d0[g.ix(i0,j0)]+t1*d0[g.ix(i0,j0+1)]) + s1*(t0*d0[g.ix(i0+1,j0)]+t1*d0[g.ix(i0+1,j0+1)]);
    } }
    set_bnd(g, b, d);
}
fn project(g: &Grid, u: &mut [f32], v: &mut [f32], p: &mut [f32], div: &mut [f32]) {
    for j in 1..=g.gh { for i in 1..=g.gw {
        let k = g.ix(i,j);
        div[k] = -0.5*(u[k+1]-u[k-1]+v[k+g.sw]-v[k-g.sw]);
        p[k] = 0.0;
    } }
    set_bnd(g,0,div); set_bnd(g,0,p);
    lin_solve(g,0,p,div,1.0,4.0,14);
    for j in 1..=g.gh { for i in 1..=g.gw {
        let k = g.ix(i,j);
        u[k] -= 0.5*(p[k+1]-p[k-1]);
        v[k] -= 0.5*(p[k+g.sw]-p[k-g.sw]);
    } }
    set_bnd(g,1,u); set_bnd(g,2,v);
}

pub struct Fluid {
    pub u: Vec<f32>, pub v: Vec<f32>, u0: Vec<f32>, v0: Vec<f32>,
    pub d: Vec<f32>, d0: Vec<f32>, p: Vec<f32>, div: Vec<f32>, curl: Vec<f32>,
}
impl Fluid {
    pub fn new(g: &Grid) -> Self {
        Self {
            u: vec![0.0; g.size], v: vec![0.0; g.size],
            u0: vec![0.0; g.size], v0: vec![0.0; g.size],
            d: vec![0.0; g.size], d0: vec![0.0; g.size],
            p: vec![0.0; g.size], div: vec![0.0; g.size], curl: vec![0.0; g.size],
        }
    }
    pub fn splat(&mut self, g: &Grid, cx: f32, cy: f32, vx: f32, vy: f32) {
        let i0 = ((cx-RAD).floor().max(1.0)) as usize;
        let i1 = ((cx+RAD).ceil().min(g.gw as f32)) as usize;
        let j0 = ((cy-RAD).floor().max(1.0)) as usize;
        let j1 = ((cy+RAD).ceil().min(g.gh as f32)) as usize;
        for j in j0..=j1 { for i in i0..=i1 {
            let dx = i as f32-cx; let dy = j as f32-cy;
            let q = (dx*dx+dy*dy)/(RAD*RAD);
            if q >= 1.0 { continue; }
            let w = (1.0-q)*(1.0-q);
            let k = g.ix(i,j);
            self.d[k] += EMIT*DT*w;
            self.u[k] += vx*w*COUPLE;
            self.v[k] += vy*w*COUPLE;
        } }
    }
    fn forces(&mut self, g: &Grid, t: f32, frame: u32, mask: &[f32], jelly: &mut Jelly) {
        for j in 1..=g.gh { for i in 1..=g.gw {
            let k = g.ix(i,j);
            self.curl[k] = 0.5*(self.v[k+1]-self.v[k-1]-self.u[k+g.sw]+self.u[k-g.sw]);
        } }
        for j in 2..g.gh { for i in 2..g.gw {
            let k = g.ix(i,j);
            if mask[k] > 0.22 { self.u[k] *= 0.6; self.v[k] *= 0.6; continue; }
            let nx0 = 0.5*(self.curl[k+1].abs()-self.curl[k-1].abs());
            let ny0 = 0.5*(self.curl[k+g.sw].abs()-self.curl[k-g.sw].abs());
            let len = (nx0*nx0+ny0*ny0).sqrt()+1e-5;
            let c = self.curl[k];
            self.u[k] += VORT*(ny0/len)*c*DT;
            self.v[k] -= VORT*(nx0/len)*c*DT;
            self.v[k] -= BUOY*self.d[k]*DT;
            if mask[k+1]>0.22 || mask[k-1]>0.22 || mask[k+g.sw]>0.22 || mask[k-g.sw]>0.22 {
                let gx = mask[k+1]-mask[k-1];
                let gy = mask[k+g.sw]-mask[k-g.sw];
                let gl = (gx*gx+gy*gy).sqrt()+1e-5;
                let nx = -gx/gl; let ny = -gy/gl;
                let vn = self.u[k]*nx + self.v[k]*ny;
                if vn < 0.0 { self.u[k] -= vn*nx*0.9; self.v[k] -= vn*ny*0.9; }
                let toward = -vn;
                if toward > 2.0 && self.d[k] > 0.10 {
                    let h = hash01(i as u32, j as u32, frame/2);
                    jelly.impact(g, i as f32, j as f32, nx, ny, self.u[k], self.v[k], toward*self.d[k], mask, h);
                }
            }
            self.u[k] += (t*0.6 + j as f32*0.08).sin()*2.0*DT;
            self.v[k] += (t*0.5 + i as f32*0.07).cos()*2.0*DT;
            let h1 = hash01(i as u32, j as u32, frame);
            let h2 = hash01(j as u32, i as u32, frame.wrapping_mul(7919));
            self.u[k] += (h1-0.5)*30.0*DT;
            self.v[k] += (h2-0.5)*30.0*DT;
            self.u[k] = (self.u[k]*DAMP).clamp(-240.0, 240.0);
            self.v[k] = (self.v[k]*DAMP).clamp(-240.0, 240.0);
        } }
    }
    pub fn step(&mut self, g: &Grid, t: f32, frame: u32, mask: &[f32], jelly: &mut Jelly) {
        self.forces(g, t, frame, mask, jelly);
        project(g, &mut self.u, &mut self.v, &mut self.p, &mut self.div);
        self.u0.clone_from(&self.u);
        self.v0.clone_from(&self.v);
        advect(g,1,&mut self.u,&self.u0,&self.u0,&self.v0);
        advect(g,2,&mut self.v,&self.v0,&self.u0,&self.v0);
        project(g, &mut self.u, &mut self.v, &mut self.p, &mut self.div);
        std::mem::swap(&mut self.d, &mut self.d0);
        let a = DT*DIFF;
        lin_solve(g,0,&mut self.d,&self.d0,a,1.0+4.0*a,6);
        std::mem::swap(&mut self.d, &mut self.d0);
        advect(g,0,&mut self.d,&self.d0,&self.u,&self.v);
        for j in 1..=g.gh { for i in 1..=g.gw {
            let k = g.ix(i,j);
            self.d[k] = (self.d[k]*DECAY - FADE).clamp(0.0, DMAX);
        } }
    }
}
