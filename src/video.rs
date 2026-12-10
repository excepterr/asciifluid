use crate::grid::Grid;
use std::io::Read;
use std::process::{Command, Stdio};

const BASE_W: usize = 200;
const BASE_H: usize = 120;
const EMBEDDED: &[u8] = include_bytes!("../assets/bloom.bin");

fn clean_cmd(prog: &str) -> Command {
    let mut c = Command::new(prog);
    c.env_remove("LD_LIBRARY_PATH").env_remove("LD_PRELOAD");
    c
}

pub fn embedded(g: &Grid) -> Vec<u8> {
    let mut raw = Vec::new();
    flate2::read::ZlibDecoder::new(EMBEDDED).read_to_end(&mut raw).expect("embedded bloom corrupt");
    let n = raw.len() / (BASE_W * BASE_H);
    if g.gw == BASE_W && g.gh == BASE_H { return raw; }
    let mut out = vec![0u8; n * g.gw * g.gh];
    for f in 0..n {
        let sb = f * BASE_W * BASE_H;
        let db = f * g.gw * g.gh;
        for j in 0..g.gh {
            for i in 0..g.gw {
                let x = (i as f32 + 0.5) * BASE_W as f32 / g.gw as f32 - 0.5;
                let y = (j as f32 + 0.5) * BASE_H as f32 / g.gh as f32 - 0.5;
                let x = x.clamp(0.0, (BASE_W - 1) as f32);
                let y = y.clamp(0.0, (BASE_H - 1) as f32);
                let x0 = x.floor() as usize; let y0 = y.floor() as usize;
                let x1 = (x0 + 1).min(BASE_W - 1); let y1 = (y0 + 1).min(BASE_H - 1);
                let tx = x - x0 as f32; let ty = y - y0 as f32;
                let a = raw[sb + y0 * BASE_W + x0] as f32;
                let b = raw[sb + y0 * BASE_W + x1] as f32;
                let c = raw[sb + y1 * BASE_W + x0] as f32;
                let d = raw[sb + y1 * BASE_W + x1] as f32;
                out[db + j * g.gw + i] = (((a * (1.0 - tx) + b * tx) * (1.0 - ty) + (c * (1.0 - tx) + d * tx) * ty)).round() as u8;
            }
        }
    }
    out
}

pub fn load(g: &Grid, path: &str, start: &str, end: &str, crop: &[u32; 4]) -> Vec<u8> {
    if path.is_empty() || !std::path::Path::new(path).exists() { return embedded(g); }
    let tail = format!(
        "fps=30,scale={}:{}:force_original_aspect_ratio=increase,crop={}:{},format=gray",
        g.gw, g.gh, g.gw, g.gh
    );
    let use_crop = crop[0] > 0 && crop[1] > 0;
    let mut a1: Vec<String> = vec!["-v".into(), "error".into(), "-i".into(), path.into()];
    if start != "0" { a1.push("-ss".into()); a1.push(start.into()); }
    if end != "0" { a1.push("-t".into()); a1.push(end.into()); }
    let vf1 = if use_crop { format!("crop={}:{}:{}:{},{}", crop[0], crop[1], crop[2], crop[3], tail) } else { tail.clone() };
    a1.push("-vf".into()); a1.push(vf1);
    a1.push("-f".into()); a1.push("rawvideo".into()); a1.push("pipe:1".into());
    let mut a2: Vec<String> = vec!["-v".into(), "error".into(), "-i".into(), path.into()];
    a2.push("-vf".into()); a2.push(tail.clone());
    a2.push("-f".into()); a2.push("rawvideo".into()); a2.push("pipe:1".into());
    for args in [a1, a2] {
        let mut child = match clean_cmd("ffmpeg").args(&args).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn() {
            Ok(c) => c,
            Err(_) => continue,
        };
        let mut buf = Vec::new();
        if let Some(mut out) = child.stdout.take() { let _ = out.read_to_end(&mut buf); }
        let mut err = String::new();
        if let Some(mut e) = child.stderr.take() { let _ = e.read_to_string(&mut err); }
        let _ = child.wait();
        if buf.len() >= g.gw * g.gh { return buf; }
        let _ = err;
    }
    embedded(g)
}

pub fn stabilize(g: &Grid, video: &mut Vec<u8>) {
    let fs = g.gw * g.gh;
    let n = video.len() / fs;
    if n < 2 { return; }
    let cw = g.gw / 4; let ch = g.gh / 4; let cs = cw * ch;
    let mut coarse = vec![0u8; n * cs];
    let mut mean = vec![0.0f32; n];
    for f in 0..n {
        let b = f * fs;
        let mut s = 0u32;
        for j in 0..ch {
            for i in 0..cw {
                let mut bs = 0u32;
                for y in 0..4 { for x in 0..4 { bs += video[b + (j * 4 + y) * g.gw + (i * 4 + x)] as u32; } }
                coarse[f * cs + j * cw + i] = (bs / 16) as u8;
                s += bs;
            }
        }
        mean[f] = s as f32 / fs as f32;
    }
    let score_c = |a: usize, b: usize, dx: i32, dy: i32| -> f32 {
        let (mut s, mut c) = (0.0f32, 0u32);
        for j in 0..ch as i32 { for i in 0..cw as i32 {
            let si = i + dx; let sj = j + dy;
            if si < 0 || si >= cw as i32 || sj < 0 || sj >= ch as i32 { continue; }
            let va = coarse[a * cs + (j as usize) * cw + i as usize] as f32 - mean[a];
            let vb = coarse[b * cs + (sj as usize) * cw + si as usize] as f32 - mean[b];
            s += (va - vb).abs(); c += 1;
        } }
        if c < (cw * ch) as u32 * 3 / 4 { return f32::INFINITY; }
        s / c as f32 + 0.02 * (dx.abs() + dy.abs()) as f32
    };
    let score_f = |a: usize, b: usize, dx: i32, dy: i32| -> f32 {
        let (mut s, mut c) = (0.0f32, 0u32);
        for j in (0..g.gh as i32).step_by(2) { for i in (0..g.gw as i32).step_by(2) {
            let si = i + dx; let sj = j + dy;
            if si < 0 || si >= g.gw as i32 || sj < 0 || sj >= g.gh as i32 { continue; }
            let va = video[a * fs + (j as usize) * g.gw + i as usize] as f32 - mean[a];
            let vb = video[b * fs + (sj as usize) * g.gw + si as usize] as f32 - mean[b];
            s += (va - vb).abs(); c += 1;
        } }
        if c < ((g.gw / 2) * (g.gh / 2)) as u32 * 3 / 4 { return f32::INFINITY; }
        s / c as f32 + 0.02 * (dx.abs() + dy.abs()) as f32
    };
    let mut dlt: Vec<(i32, i32)> = vec![(0, 0)];
    for f in 1..n {
        let (mut bx, mut by, mut best) = (0i32, 0i32, f32::INFINITY);
        for dy in -8..=8 { for dx in -8..=8 {
            let s = score_c(f - 1, f, dx, dy);
            if s < best { best = s; bx = dx; by = dy; }
        } }
        if !best.is_finite() { bx = 0; by = 0; }
        let (cx0, cy0) = (bx * 4, by * 4);
        let (mut fx, mut fy, mut bf) = (cx0, cy0, f32::INFINITY);
        for dy in (cy0 - 3)..=(cy0 + 3) { for dx in (cx0 - 3)..=(cx0 + 3) {
            let s = score_f(f - 1, f, dx, dy);
            if s < bf { bf = s; fx = dx; fy = dy; }
        } }
        if !bf.is_finite() { fx = 0; fy = 0; }
        dlt.push((fx.clamp(-12, 12), fy.clamp(-12, 12)));
    }
    let mut cam: Vec<(f32, f32)> = Vec::with_capacity(n);
    let (mut ax, mut ay) = (0.0f32, 0.0f32);
    for f in 0..n {
        if f > 0 {
            let lo = f.saturating_sub(2); let hi = (f + 2).min(n - 1);
            let mut xs: Vec<i32> = (lo..=hi).map(|k| dlt[k].0).collect();
            let mut ys: Vec<i32> = (lo..=hi).map(|k| dlt[k].1).collect();
            xs.sort(); ys.sort();
            ax = (ax + xs[xs.len() / 2] as f32).clamp(-40.0, 40.0);
            ay = (ay + ys[ys.len() / 2] as f32).clamp(-40.0, 40.0);
        }
        cam.push((ax, ay));
    }
    let mut out = vec![0u8; video.len()];
    for f in 0..n {
        let (ox, oy) = cam[f];
        let b = f * fs;
        for j in 0..g.gh { for i in 0..g.gw {
            let sx = i as f32 + ox; let sy = j as f32 + oy;
            let x0 = sx.floor(); let y0 = sy.floor();
            let tx = sx - x0; let ty = sy - y0;
            let x0i = x0 as i32; let y0i = y0 as i32;
            let mut v = 0.0f32;
            for (yy, wy) in [(y0i, 1.0 - ty), (y0i + 1, ty)] {
                for (xx, wx) in [(x0i, 1.0 - tx), (x0i + 1, tx)] {
                    if xx >= 0 && xx < g.gw as i32 && yy >= 0 && yy < g.gh as i32 {
                        v += wx * wy * video[b + (yy as usize) * g.gw + xx as usize] as f32;
                    }
                }
            }
            out[b + j * g.gw + i] = v.round() as u8;
        } }
    }
    *video = out;
}

pub fn sample(g: &Grid, v: &[u8], base: usize, x: f32, y: f32) -> f32 {
    let x = x.clamp(0.0, (g.gw - 1) as f32);
    let y = y.clamp(0.0, (g.gh - 1) as f32);
    let x0 = x.floor() as usize; let y0 = y.floor() as usize;
    let x1 = (x0 + 1).min(g.gw - 1); let y1 = (y0 + 1).min(g.gh - 1);
    let tx = x - x0 as f32; let ty = y - y0 as f32;
    let a = v[base + y0 * g.gw + x0] as f32;
    let b = v[base + y0 * g.gw + x1] as f32;
    let c = v[base + y1 * g.gw + x0] as f32;
    let d = v[base + y1 * g.gw + x1] as f32;
    ((a * (1.0 - tx) + b * tx) * (1.0 - ty) + (c * (1.0 - tx) + d * tx) * ty) / 255.0
}

pub fn scan_files() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let home = std::env::var("HOME").unwrap_or_default();
    let dirs = [
        "videos".to_string(),
        "./videos".to_string(),
        format!("{}/videos", home),
        format!("{}/Videos", home),
        format!("{}/Downloads", home),
        format!("{}/Загрузки", home),
        format!("{}/Desktop", home),
    ];
    for d in dirs {
        if let Ok(rd) = std::fs::read_dir(&d) {
            for e in rd.flatten() {
                let p = e.path();
                if let Some(ext) = p.extension().and_then(|x| x.to_str()) {
                    if ["mp4", "webm", "mkv", "mov"].contains(&ext.to_lowercase().as_str()) {
                        let s = std::fs::canonicalize(&p)
                            .map(|c| c.to_string_lossy().to_string())
                            .unwrap_or_else(|_| p.to_string_lossy().to_string());
                        if !out.contains(&s) { out.push(s); }
                    }
                }
            }
        }
    }
    out.sort();
    out.truncate(12);
    out
}
