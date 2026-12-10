use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Clone)]
pub struct Config {
    pub theme: String,
    pub cols: usize,
    pub speed: f32,
    pub gain: f32,
    pub font_family: String,
    pub font_size: u32,
    pub video: String,
    pub start: String,
    pub end: String,
    pub crop: [u32; 4],
    pub stabilize: bool,
    pub ui_open: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            theme: "ash".into(), cols: 200, speed: 1.5, gain: 1.0,
            font_family: "Inter".into(), font_size: 22,
            video: "blooming_whiterose_flower_720.mp4".into(),
            start: "1".into(), end: "47".into(),
            crop: [900, 540, 190, 180], stabilize: true, ui_open: true,
        }
    }
}

fn path() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(app) = std::env::var("APPDATA") {
            return PathBuf::from(app).join("asciimagnolia").join("config.cfg");
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    let xdg = std::env::var("XDG_CONFIG_HOME").unwrap_or_else(|_| format!("{}/.config", home));
    PathBuf::from(xdg).join("asciimagnolia").join("config.cfg")
}

pub fn load() -> Config {
    let mut c = Config::default();
    let Ok(s) = std::fs::read_to_string(path()) else { return c };
    let mut m: HashMap<String, String> = HashMap::new();
    for line in s.lines() {
        if let Some((k, v)) = line.split_once('=') {
            m.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    let g = |k: &str| m.get(k).cloned();
    if let Some(v) = g("theme") { c.theme = v; }
    if let Some(v) = g("cols") { c.cols = v.parse().unwrap_or(c.cols); }
    if let Some(v) = g("speed") { c.speed = v.parse().unwrap_or(c.speed); }
    if let Some(v) = g("gain") { c.gain = v.parse().unwrap_or(c.gain); }
    if let Some(v) = g("font_family") { c.font_family = v; }
    if let Some(v) = g("font_size") { c.font_size = v.parse().unwrap_or(c.font_size); }
    if let Some(v) = g("video") { c.video = v; }
    if let Some(v) = g("start") { c.start = v; }
    if let Some(v) = g("end") { c.end = v; }
    if let Some(v) = g("crop") {
        let p: Vec<u32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        if p.len() == 4 { c.crop = [p[0], p[1], p[2], p[3]]; }
    }
    if let Some(v) = g("stabilize") { c.stabilize = v == "true"; }
    if let Some(v) = g("ui_open") { c.ui_open = v == "true"; }
    c
}

pub fn save(c: &Config) {
    let p = path();
    if let Some(parent) = p.parent() { let _ = std::fs::create_dir_all(parent); }
    let s = format!(
        "theme={}\ncols={}\nspeed={}\ngain={}\nfont_family={}\nfont_size={}\nvideo={}\nstart={}\nend={}\ncrop={},{},{},{}\nstabilize={}\nui_open={}\n",
        c.theme, c.cols, c.speed, c.gain, c.font_family, c.font_size, c.video, c.start, c.end,
        c.crop[0], c.crop[1], c.crop[2], c.crop[3], c.stabilize, c.ui_open
    );
    let _ = std::fs::write(p, s);
}
