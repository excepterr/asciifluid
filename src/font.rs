use rusttype::{Font, Scale, point};
use std::cell::RefCell;
use std::collections::HashMap;
use std::process::Command;

struct Glyph { w: usize, h: usize, left: i32, top: i32, adv: f32, a: Vec<f32> }

pub struct UiFont {
    font: Font<'static>,
    cache: RefCell<HashMap<(char, u32), Glyph>>,
    pub family: String,
}

fn system_font_paths() -> Vec<std::path::PathBuf> {
    let mut v = Vec::new();
    #[cfg(target_os = "windows")]
    {
        let root = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
        let dir = std::path::PathBuf::from(root).join("Fonts");
        for name in ["segoeui.ttf", "arial.ttf", "tahoma.ttf", "calibri.ttf", "consola.ttf"] {
            v.push(dir.join(name));
        }
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().and_then(|x| x.to_str()).map(|x| x.eq_ignore_ascii_case("ttf")).unwrap_or(false) {
                    v.push(p);
                }
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        for p in [
            "/System/Library/Fonts/Supplemental/Arial.ttf",
            "/System/Library/Fonts/Supplemental/Helvetica.ttf",
            "/Library/Fonts/Arial.ttf",
            "/System/Library/Fonts/Menlo.ttc",
        ] {
            v.push(std::path::PathBuf::from(p));
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        if let Ok(o) = Command::new("fc-match").args(["-f", "%{file}", "sans-serif"]).output() {
            let p = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if !p.is_empty() { v.push(std::path::PathBuf::from(p)); }
        }
        for p in [
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/TTF/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
            "/usr/share/fonts/liberation/LiberationSans-Regular.ttf",
            "/usr/share/fonts/noto/NotoSans-Regular.ttf",
        ] {
            v.push(std::path::PathBuf::from(p));
        }
    }
    v
}

pub fn families() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        if let Ok(o) = Command::new("fc-list").args([":", "family"]).output() {
            let s = String::from_utf8_lossy(&o.stdout);
            for line in s.lines() {
                if let Some(f) = line.split(',').next() {
                    let f = f.trim().to_string();
                    if !f.is_empty() && !out.iter().any(|x| x.eq_ignore_ascii_case(&f)) { out.push(f); }
                }
            }
        }
    }
    #[cfg(target_os = "windows")]
    {
        let root = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
        if let Ok(rd) = std::fs::read_dir(std::path::PathBuf::from(root).join("Fonts")) {
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().and_then(|x| x.to_str()).map(|x| x.eq_ignore_ascii_case("ttf")).unwrap_or(false) {
                    if let Some(stem) = p.file_stem().and_then(|x| x.to_str()) {
                        let f = stem.to_string();
                        if !out.iter().any(|x| x.eq_ignore_ascii_case(&f)) { out.push(f); }
                    }
                }
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        for f in ["Arial", "Helvetica", "Menlo", "Courier New"] { out.push(f.to_string()); }
    }
    out.sort();
    if out.is_empty() { out.push("System".into()); }
    out
}

fn resolve(requested: &str, installed: &[String]) -> String {
    if installed.iter().any(|f| f.eq_ignore_ascii_case(requested)) { return requested.to_string(); }
    for pref in ["Inter", "JetBrains Mono", "Fira Code", "IBM Plex Mono", "Ubuntu", "Cantarell", "Noto Sans", "DejaVu Sans", "Segoe UI", "Arial"] {
        if installed.iter().any(|f| f.eq_ignore_ascii_case(pref)) { return pref.to_string(); }
    }
    installed.first().cloned().unwrap_or_else(|| "System".into())
}

pub fn resolve_bytes(requested: &str, installed: &[String]) -> Option<(Vec<u8>, String)> {
    let fam = resolve(requested, installed);
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        if let Ok(o) = Command::new("fc-match").args(["-f", "%{file}", &fam]).output() {
            let p = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if !p.is_empty() {
                if let Ok(b) = std::fs::read(&p) { return Some((b, fam)); }
            }
        }
    }
    #[cfg(target_os = "windows")]
    {
        let root = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
        let dir = std::path::PathBuf::from(root).join("Fonts");
        let cand = dir.join(format!("{}.ttf", fam.to_lowercase().replace(' ', "")));
        if let Ok(b) = std::fs::read(&cand) { return Some((b, fam)); }
    }
    for p in system_font_paths() {
        if let Ok(b) = std::fs::read(&p) {
            if Font::try_from_vec(b.clone()).is_some() { return Some((b, fam)); }
        }
    }
    None
}

impl UiFont {
    pub fn load(requested: &str, installed: &[String]) -> Option<UiFont> {
        let (bytes, fam) = resolve_bytes(requested, installed)?;
        let font = Font::try_from_vec(bytes)?;
        Some(UiFont { font, cache: RefCell::new(HashMap::new()), family: fam })
    }

    fn glyph(&self, c: char, size: u32) -> Option<Glyph> {
        if let Some(g) = self.cache.borrow().get(&(c, size)) {
            return Some(Glyph { w: g.w, h: g.h, left: g.left, top: g.top, adv: g.adv, a: g.a.clone() });
        }
        let scaled = self.font.glyph(c).scaled(Scale::uniform(size as f32));
        let adv = scaled.h_metrics().advance_width;
        let g = scaled.positioned(point(0.0, 0.0));
        let bb = g.pixel_bounding_box()?;
        let w = (bb.max.x - bb.min.x) as usize;
        let h = (bb.max.y - bb.min.y) as usize;
        if w == 0 || h == 0 { return None; }
        let mut a = vec![0.0f32; w * h];
        g.draw(|x, y, v| { a[(y as usize) * w + x as usize] = v; });
        let gl = Glyph { w, h, left: bb.min.x, top: bb.min.y, adv, a };
        self.cache.borrow_mut().insert((c, size), Glyph { w: gl.w, h: gl.h, left: gl.left, top: gl.top, adv: gl.adv, a: gl.a.clone() });
        Some(gl)
    }

    pub fn measure(&self, s: &str, size: u32) -> f32 {
        let mut w = 0.0;
        for c in s.chars() { if let Some(g) = self.glyph(c, size) { w += g.adv; } }
        w
    }

    pub fn draw(&self, buf: &mut [u32], win_w: usize, win_h: usize, s: &str, x: f32, baseline: f32, size: u32, col: u32) -> f32 {
        let (cr, cg, cb) = (((col >> 16) & 255) as f32, ((col >> 8) & 255) as f32, (col & 255) as f32);
        let mut cx = x;
        for c in s.chars() {
            if let Some(g) = self.glyph(c, size) {
                for py in 0..g.h {
                    for px in 0..g.w {
                        let a = g.a[py * g.w + px];
                        if a <= 0.01 { continue; }
                        let sx = cx as i32 + g.left + px as i32;
                        let sy = baseline as i32 + g.top + py as i32;
                        if sx < 0 || sx >= win_w as i32 || sy < 0 || sy >= win_h as i32 { continue; }
                        let o = buf[sy as usize * win_w + sx as usize];
                        let r = ((o >> 16) & 255) as f32 * (1.0 - a) + cr * a;
                        let gg = ((o >> 8) & 255) as f32 * (1.0 - a) + cg * a;
                        let b = (o & 255) as f32 * (1.0 - a) + cb * a;
                        buf[sy as usize * win_w + sx as usize] = ((r as u32) << 16) | ((gg as u32) << 8) | (b as u32);
                    }
                }
                cx += g.adv;
            }
        }
        cx - x
    }
}
