#[derive(Clone)]
pub struct Theme {
    pub name: &'static str,
    pub ramp: [u32; 10],
    pub bg: u32,
    pub smoke: [u32; 5],
    pub accent: u32,
    pub text: u32,
}

fn ch(c: u32, s: usize) -> f32 { ((c >> s) & 255) as f32 }
fn pack(r: f32, g: f32, b: f32) -> u32 {
    ((r.clamp(0.0, 255.0) as u32) << 16) | ((g.clamp(0.0, 255.0) as u32) << 8) | (b.clamp(0.0, 255.0) as u32)
}
pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    pack(ch(a,16)+(ch(b,16)-ch(a,16))*t, ch(a,8)+(ch(b,8)-ch(a,8))*t, ch(a,0)+(ch(b,0)-ch(a,0))*t)
}
pub fn scale(c: u32, f: f32) -> u32 { pack(ch(c,16)*f, ch(c,8)*f, ch(c,0)*f) }

fn from_top(name: &'static str, top: u32, gain: f32) -> Theme {
    let dark = scale(top, 0.10);
    let mut ramp = [0u32; 10];
    for i in 0..10 {
        ramp[i] = scale(mix(dark, top, i as f32 / 9.0), gain);
    }
    let bg = scale(dark, 0.5);
    Theme {
        name,
        ramp,
        bg,
        smoke: [bg, scale(mix(bg, top, 0.40), gain), scale(mix(bg, top, 0.55), gain),
                scale(mix(bg, top, 0.70), gain), scale(mix(bg, top, 0.85), gain)],
        accent: mix(top, 0xffffff, 0.55),
        text: mix(top, 0xffffff, 0.78),
    }
}

pub fn themes(gain: f32) -> Vec<Theme> {
    let ash = Theme {
        name: "ash",
        ramp: [0x000000, 0x3a3a35, 0x474741, 0x565650, 0x666660,
               0x787872, 0x8a8a84, 0x9c9c96, 0xb4b4ae, 0xccccc6],
        bg: 0x050505,
        smoke: [0x050505, 0x30302c, 0x3c3c37, 0x4a4a44, 0x585852],
        accent: 0xc4c4be,
        text: 0xd0d0ca,
    };
    let mut v = vec![ash];
    v.push(from_top("teal", 0x1a3e37, gain));
    v.push(from_top("coral", 0x562b20, gain));
    v.push(from_top("iris", 0x282e5d, gain));
    for t in v.iter_mut().skip(1) {
        for i in 0..10 { t.ramp[i] = scale(t.ramp[i], 1.0); }
    }
    v
}
pub fn index_of(name: &str) -> usize {
    match name { "teal" => 1, "coral" => 2, "iris" => 3, _ => 0 }
}
