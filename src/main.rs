use minifb::{Key, MouseMode, Window, WindowOptions};

// ---- сетка / окно ----
const CELL: usize = 8;
const GW: usize = 160;
const GH: usize = 90;
const WIN_W: usize = GW * CELL;
const WIN_H: usize = GH * CELL;
const SW: usize = GW + 2;
const SIZE: usize = SW * (GH + 2);
const DT: f32 = 1.0 / 60.0;

// ---- симуляция ----
const VORT: f32 = 14.0;    // завихрения
const BUOY: f32 = 14.0;    // лёгкий подъём вверх
const DIFF: f32 = 0.8;
const DECAY: f32 = 0.996;  // дым живёт долго, заполняет кадр
const FADE: f32 = 0.0012;
const DMAX: f32 = 2.2;
const EMIT: f32 = 16.0;
const RAD: f32 = 5.0;
const DAMP: f32 = 0.996;
const COUPLE: f32 = 0.8;   // сколько импульса курсора передаётся дыму

// ---- палитра ----
const FG: u32 = 0x767674;      // основной серый символов
const FG_DIM: u32 = 0x454542;  // самая тонкая дымка
const BG_OUT: u32 = 0x000000;  // пусто
const BG_LOW: u32 = 0x0b0b0a;
const BG_MID: u32 = 0x10100f;
const BG_HIGH: u32 = 0x161615;

// 8x8 глифы: . : - = * + # @
const GLYPHS: [[u8; 8]; 8] = [
    [0x00,0x00,0x00,0x18,0x18,0x00,0x00,0x00],
    [0x00,0x18,0x18,0x00,0x00,0x18,0x18,0x00],
    [0x00,0x00,0x00,0x00,0x7E,0x00,0x00,0x00],
    [0x00,0x00,0x7E,0x00,0x00,0x7E,0x00,0x00],
    [0x42,0x24,0x18,0x7E,0x18,0x24,0x42,0x00],
    [0x00,0x18,0x18,0x7E,0x7E,0x18,0x18,0x00],
    [0x00,0x24,0x7E,0x24,0x24,0x7E,0x24,0x00],
    [0x00,0x3C,0x7E,0x66,0x66,0x7E,0x3C,0x00],
];

#[inline(always)]
fn ix(x: usize, y: usize) -> usize { x + y * SW }

fn hash01(x: u32, y: u32, f: u32) -> f32 {
    let mut h = x.wrapping_mul(374761393) ^ y.wrapping_mul(668265263) ^ f.wrapping_mul(2246822519);
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    h ^= h >> 16;
    (h & 0xFFFF) as f32 / 65535.0
}

// плотность -> (цвет символов, фон, глиф)
fn pick(dv: f32) -> (u32, u32, i32) {
    if dv < 0.02 { (0, BG_OUT, -1) }
    else if dv < 0.15 { (FG_DIM, BG_LOW, 0) }
    else if dv < 0.45 { (FG, BG_LOW, 0) }
    else if dv < 0.70 { (FG, BG_MID, 1) }
    else if dv < 0.95 { (FG, BG_MID, 2) }
    else if dv < 1.20 { (FG, BG_MID, 3) }
    else if dv < 1.50 { (FG, BG_HIGH, 4) }
    else if dv < 1.80 { (FG, BG_HIGH, 5) }
    else if dv < 2.05 { (FG, BG_HIGH, 6) }
    else { (FG, BG_HIGH, 7) }
}

// ---- solver (stable fluids) ----
fn set_bnd(b: i32, x: &mut [f32]) {
    for i in 1..=GW {
        x[ix(i, 0)]      = if b == 2 { -x[ix(i, 1)] }  else { x[ix(i, 1)] };
        x[ix(i, GH + 1)] = if b == 2 { -x[ix(i, GH)] } else { x[ix(i, GH)] };
    }
    for j in 1..=GH {
        x[ix(0, j)]      = if b == 1 { -x[ix(1, j)] }  else { x[ix(1, j)] };
        x[ix(GW + 1, j)] = if b == 1 { -x[ix(GW, j)] } else { x[ix(GW, j)] };
    }
    x[ix(0, 0)]           = 0.5 * (x[ix(1, 0)] + x[ix(0, 1)]);
    x[ix(0, GH + 1)]      = 0.5 * (x[ix(1, GH + 1)] + x[ix(0, GH)]);
    x[ix(GW + 1, 0)]      = 0.5 * (x[ix(GW, 0)] + x[ix(GW + 1, 1)]);
    x[ix(GW + 1, GH + 1)] = 0.5 * (x[ix(GW, GH + 1)] + x[ix(GW + 1, GH)]);
}

fn lin_solve(b: i32, x: &mut [f32], x0: &[f32], a: f32, c: f32, iters: usize) {
    let inv_c = 1.0 / c;
    for _ in 0..iters {
        for j in 1..=GH {
            for i in 1..=GW {
                let k = ix(i, j);
                x[k] = (x0[k] + a * (x[k - 1] + x[k + 1] + x[k - SW] + x[k + SW])) * inv_c;
            }
        }
        set_bnd(b, x);
    }
}

fn advect(b: i32, d: &mut [f32], d0: &[f32], u: &[f32], v: &[f32]) {
    for j in 1..=GH {
        for i in 1..=GW {
            let k = ix(i, j);
            let x = (i as f32 - DT * u[k]).clamp(0.5, GW as f32 + 0.5);
            let y = (j as f32 - DT * v[k]).clamp(0.5, GH as f32 + 0.5);
            let i0 = x as usize; let j0 = y as usize;
            let s1 = x - i0 as f32; let s0 = 1.0 - s1;
            let t1 = y - j0 as f32; let t0 = 1.0 - t1;
            d[k] = s0 * (t0 * d0[ix(i0, j0)] + t1 * d0[ix(i0, j0 + 1)])
                 + s1 * (t0 * d0[ix(i0 + 1, j0)] + t1 * d0[ix(i0 + 1, j0 + 1)]);
        }
    }
    set_bnd(b, d);
}

fn project(u: &mut [f32], v: &mut [f32], p: &mut [f32], div: &mut [f32]) {
    for j in 1..=GH {
        for i in 1..=GW {
            let k = ix(i, j);
            div[k] = -0.5 * (u[k + 1] - u[k - 1] + v[k + SW] - v[k - SW]);
            p[k] = 0.0;
        }
    }
    set_bnd(0, div); set_bnd(0, p);
    lin_solve(0, p, div, 1.0, 4.0, 14);
    for j in 1..=GH {
        for i in 1..=GW {
            let k = ix(i, j);
            u[k] -= 0.5 * (p[k + 1] - p[k - 1]);
            v[k] -= 0.5 * (p[k + SW] - p[k - SW]);
        }
    }
    set_bnd(1, u); set_bnd(2, v);
}

struct Fluid {
    u: Vec<f32>, v: Vec<f32>, u0: Vec<f32>, v0: Vec<f32>,
    d: Vec<f32>, d0: Vec<f32>, p: Vec<f32>, div: Vec<f32>, curl: Vec<f32>,
}

impl Fluid {
    fn new() -> Self {
        Self {
            u: vec![0.0; SIZE], v: vec![0.0; SIZE],
            u0: vec![0.0; SIZE], v0: vec![0.0; SIZE],
            d: vec![0.0; SIZE], d0: vec![0.0; SIZE],
            p: vec![0.0; SIZE], div: vec![0.0; SIZE], curl: vec![0.0; SIZE],
        }
    }

    fn clear(&mut self) {
        self.u.fill(0.0); self.v.fill(0.0); self.d.fill(0.0);
    }

    fn splat(&mut self, cx: f32, cy: f32, vx: f32, vy: f32, t: f32) {
        let i0 = ((cx - RAD).floor().max(1.0)) as usize;
        let i1 = ((cx + RAD).ceil().min(GW as f32)) as usize;
        let j0 = ((cy - RAD).floor().max(1.0)) as usize;
        let j1 = ((cy + RAD).ceil().min(GH as f32)) as usize;
        for j in j0..=j1 {
            for i in i0..=i1 {
                let dx = i as f32 - cx; let dy = j as f32 - cy;
                let q = (dx * dx + dy * dy) / (RAD * RAD);
                if q >= 1.0 { continue; }
                let w = (1.0 - q) * (1.0 - q);
                let k = ix(i, j);
                self.d[k] += EMIT * DT * w;
                self.u[k] += vx * w * COUPLE;
                self.v[k] += vy * w * COUPLE;
                self.u[k] += (t * 2.6).sin() * 5.0 * DT * w;
                self.v[k] -= 10.0 * DT * w;
            }
        }
    }

    fn forces(&mut self, t: f32, frame: u32) {
        for j in 1..=GH {
            for i in 1..=GW {
                let k = ix(i, j);
                self.curl[k] = 0.5 * (self.v[k + 1] - self.v[k - 1] - self.u[k + SW] + self.u[k - SW]);
            }
        }
        for j in 2..GH {
            for i in 2..GW {
                let k = ix(i, j);
                let nx = 0.5 * (self.curl[k + 1].abs() - self.curl[k - 1].abs());
                let ny = 0.5 * (self.curl[k + SW].abs() - self.curl[k - SW].abs());
                let len = (nx * nx + ny * ny).sqrt() + 1e-5;
                let c = self.curl[k];
                self.u[k] += VORT * (ny / len) * c * DT;
                self.v[k] -= VORT * (nx / len) * c * DT;
                self.v[k] -= BUOY * self.d[k] * DT;
                // медленное блуждание всего поля + лёгкий шум, чтобы дым клубился сам
                self.u[k] += (t * 0.6 + j as f32 * 0.08).sin() * 3.0 * DT;
                self.v[k] += (t * 0.5 + i as f32 * 0.07).cos() * 3.0 * DT;
                let h1 = hash01(i as u32, j as u32, frame);
                let h2 = hash01(j as u32, i as u32, frame.wrapping_mul(7919));
                self.u[k] += (h1 - 0.5) * 40.0 * DT;
                self.v[k] += (h2 - 0.5) * 40.0 * DT;
                self.u[k] = (self.u[k] * DAMP).clamp(-240.0, 240.0);
                self.v[k] = (self.v[k] * DAMP).clamp(-240.0, 240.0);
            }
        }
    }

    fn step(&mut self, t: f32, frame: u32) {
        self.forces(t, frame);
        project(&mut self.u, &mut self.v, &mut self.p, &mut self.div);
        self.u0.clone_from(&self.u);
        self.v0.clone_from(&self.v);
        advect(1, &mut self.u, &self.u0, &self.u0, &self.v0);
        advect(2, &mut self.v, &self.v0, &self.u0, &self.v0);
        project(&mut self.u, &mut self.v, &mut self.p, &mut self.div);

        std::mem::swap(&mut self.d, &mut self.d0);
        let a = DT * DIFF;
        lin_solve(0, &mut self.d, &self.d0, a, 1.0 + 4.0 * a, 6);
        std::mem::swap(&mut self.d, &mut self.d0);
        advect(0, &mut self.d, &self.d0, &self.u, &self.v);

        for j in 1..=GH {
            for i in 1..=GW {
                let k = ix(i, j);
                self.d[k] = (self.d[k] * DECAY - FADE).clamp(0.0, DMAX);
            }
        }
    }

    fn render(&self, buf: &mut [u32], frame: u32) {
        for j in 1..=GH {
            for i in 1..=GW {
                let d = self.d[ix(i, j)];
                let n = hash01(i as u32, j as u32, frame / 3);
                let dv = d * (0.92 + 0.16 * n);
                let (fg, bg, gi) = pick(dv);

                let px0 = (i - 1) * CELL;
                let py0 = (j - 1) * CELL;
                for yy in 0..CELL {
                    let bits = if gi >= 0 { GLYPHS[gi as usize][yy * 8 / CELL] } else { 0 };
                    let base = (py0 + yy) * WIN_W + px0;
                    for xx in 0..CELL {
                        buf[base + xx] = if bits & (0x80 >> (xx * 8 / CELL)) != 0 { fg } else { bg };
                    }
                }
            }
        }
    }
}

fn main() {
    let mut window = Window::new(
        "ascii fluid",
        WIN_W, WIN_H,
        WindowOptions { resize: false, ..WindowOptions::default() },
    ).unwrap();
    window.set_target_fps(60);

    let mut fluid = Fluid::new();
    let mut buf = vec![0u32; WIN_W * WIN_H];

    // стартовое облако, чтобы кадр не был пустым
    for j in 1..=GH {
        for i in 1..=GW {
            let dx = i as f32 - GW as f32 * 0.5;
            let dy = j as f32 - GH as f32 * 0.5;
            let q = (dx * dx + dy * dy) / 100.0;
            if q < 1.0 {
                let w = 1.0 - q;
                fluid.d[ix(i, j)] = 1.8 * w;
                fluid.v[ix(i, j)] = -20.0 * w;
            }
        }
    }

    let mut prev: Option<(f32, f32)> = None;
    let mut frame: u32 = 0;

    while window.is_open() && !window.is_key_down(Key::Escape) {
        if window.is_key_down(Key::R) { fluid.clear(); }
        let t = frame as f32 * DT;

        if let Some((px, py)) = window.get_mouse_pos(MouseMode::Clamp) {
            let cx = px / CELL as f32 + 0.5;
            let cy = py / CELL as f32 + 0.5;
            let (vx, vy) = match prev {
                Some((lx, ly)) => ((cx - lx) / DT, (cy - ly) / DT),
                None => (0.0, 0.0),
            };
            fluid.splat(cx, cy, vx.clamp(-220.0, 220.0), vy.clamp(-220.0, 220.0), t);
            prev = Some((cx, cy));
        } else {
            prev = None;
        }

        fluid.step(t, frame);
        fluid.render(&mut buf, frame);
        window.update_with_buffer(&buf, WIN_W, WIN_H).unwrap();
        frame = frame.wrapping_add(1);
    }
}
