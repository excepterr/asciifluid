mod config;
mod fluid;
mod font;
mod grid;
mod imgui_sw;
mod jelly;
mod render;
mod theme;
mod ui;
mod video;

use fluid::DT;
use grid::Grid;
use minifb::{Key, MouseButton, MouseMode, Window, WindowOptions};

const BUILTIN_NAME: &str = "blooming_whiterose_flower_720.mp4";

fn pick(files: &[String], i: usize) -> String {
    match files.get(i) {
        Some(s) if s == BUILTIN_NAME => String::new(),
        Some(s) => s.clone(),
        None => String::new(),
    }
}

fn main() {
    let cfg = config::load();
    let installed = font::families();
    let (bytes, fam) = font::resolve_bytes(&cfg.font_family, &installed)
        .expect("не найден ни один системный шрифт");
    let mut ui_font = font::UiFont::load(&fam, &installed).unwrap();
    let mut families = installed;
    if !families.iter().any(|f| f.eq_ignore_ascii_case(&fam)) {
        families.insert(0, fam.clone());
    }
    let mut gui = ui::Gui::new(bytes);

    let mut g = Grid::from_cols(cfg.cols);
    let mut files = video::scan_files();
    files.retain(|f| f.rsplit('/').next().unwrap_or(f) != BUILTIN_NAME);
    files.insert(0, BUILTIN_NAME.into());
    let mut video_path = pick(&files, files.iter().position(|f| *f == cfg.video).unwrap_or(0));
    if !video_path.is_empty() && !std::path::Path::new(&video_path).exists() {
        video_path = String::new();
    }
    let mut raw = video::load(&g, &video_path, &cfg.start, &cfg.end, &cfg.crop);
    if cfg.stabilize { video::stabilize(&g, &mut raw); }
    let mut nframes = raw.len() / (g.gw * g.gh);

    let mut fluid = fluid::Fluid::new(&g);
    let mut jelly = jelly::Jelly::new(&g);
    let mut buf = vec![0u32; g.win_w * g.win_h];
    let mut vbuf = vec![0.0f32; g.size];
    let mut cbuf = vec![0.0f32; g.size];

    let mut st = ui::UiState::new(
        cfg.cols, cfg.speed, cfg.gain, cfg.font_size,
        theme::index_of(&cfg.theme), cfg.ui_open, cfg.stabilize,
    );
    st.font_idx = families.iter().position(|f| f.eq_ignore_ascii_case(&fam)).unwrap_or(0);
    st.file_idx = files.iter().position(|f| *f == cfg.video).unwrap_or(0);

    let mut window = Window::new("ascii bloom", g.win_w, g.win_h,
        WindowOptions { resize: false, ..WindowOptions::default() }).unwrap();
    window.set_target_fps(60);

    let mut prev_left = false;
    let mut f1_prev = false;
    let mut prev_mouse: Option<(f32, f32)> = None;
    let mut frame: u32 = 0;
    let mut zoom = 1.0f32;
    let mut zoom_target = 1.0f32;
    let mut pct_timer = 0.0f32;
    let mut themes = theme::themes(st.gain);

    while window.is_open() && !window.is_key_down(Key::Escape) {
        let t = frame as f32 * DT;
        let mouse = window.get_mouse_pos(MouseMode::Clamp).unwrap_or((0.0, 0.0));
        let left = window.get_mouse_down(MouseButton::Left);
        let release = !left && prev_left;
        prev_left = left;
        let wheel = window.get_scroll_wheel().map(|w| w.1).unwrap_or(0.0);

        let f1 = window.is_key_down(Key::F1);
        if f1 && !f1_prev { st.open = !st.open; st.save = true; }
        f1_prev = f1;
        if window.is_key_down(Key::R) { st.reset = true; }
        if release { /* ImGui сам отпускает drag */ }

        let panel_rect = (g.win_w as f32 - 352.0, 12.0, 340.0, g.win_h as f32 - 24.0);
        let over_panel = st.open && (
            (mouse.0 >= panel_rect.0 && mouse.0 <= panel_rect.0 + panel_rect.2
                && mouse.1 >= panel_rect.1 && mouse.1 <= panel_rect.1 + panel_rect.3)
            || gui.want_mouse()
        );

        if wheel != 0.0 && !over_panel {
            let wy = wheel.clamp(-2.5, 2.5);
            zoom_target = (zoom_target * (1.0 + wy * 0.06)).clamp(0.5, 2.5);
            pct_timer = 2.0;
        }
        zoom += (zoom_target - zoom) * 0.07;
        if pct_timer > 0.0 { pct_timer -= DT; }

        if !over_panel {
            let cx = mouse.0 / g.cell as f32 + 0.5;
            let cy = mouse.1 / g.cell as f32 + 0.5;
            let (vx, vy) = match prev_mouse {
                Some((lx, ly)) => ((cx - lx) / DT, (cy - ly) / DT),
                None => (0.0, 0.0),
            };
            fluid.splat(&g, cx, cy, vx.clamp(-220.0, 220.0), vy.clamp(-220.0, 220.0));
            prev_mouse = Some((cx, cy));
        } else {
            prev_mouse = None;
        }

        let hold = 20usize;
        let cycle = 2 * nframes + 2 * hold;
        let p = ((frame as f32 / 60.0 * 24.0 * st.speed) as usize) % cycle;
        let vf = if p < nframes { p }
            else if p < nframes + hold { nframes - 1 }
            else if p < 2 * nframes + hold { 2 * nframes + hold - 1 - p }
            else { 0 };
        let vbase = vf * g.gw * g.gh;

        let ccx = (g.gw - 1) as f32 * 0.5;
        let ccy = (g.gh - 1) as f32 * 0.5;
        for j in 1..=g.gh {
            for i in 1..=g.gw {
                let k = g.ix(i, j);
                let px = (i - 1) as f32;
                let py = (j - 1) as f32;
                let sx = ccx + (px - ccx) / zoom - jelly.jx[k];
                let sy = ccy + (py - ccy) / zoom - jelly.jy[k];
                vbuf[k] = video::sample(&g, &raw, vbase, sx, sy) * (1.0 - jelly.hole[k]);
            }
        }

        fluid.step(&g, t, frame, &vbuf, &mut jelly);
        jelly.update(&g, DT);
        jelly.render(&g, &mut cbuf);

        themes = theme::themes(st.gain);
        render::compose(&g, &mut buf, &vbuf, &cbuf, &fluid.d, &themes[st.theme_idx], frame);

        gui.style(&themes[st.theme_idx]);
        gui.frame(&mut st, g.win_w, g.win_h, mouse.0, mouse.1, left, wheel, &themes, &families, &files);
        gui.render(&mut buf, g.win_w, g.win_h);

        if pct_timer > 0.0 {
            let pct = format!("{}%", (zoom * 100.0).round() as u32);
            ui_font.draw(&mut buf, g.win_w, g.win_h, &pct, 14.0, 30.0, st.font_size as u32, themes[st.theme_idx].text);
        }

        if st.reset { st.reset = false; fluid = fluid::Fluid::new(&g); jelly = jelly::Jelly::new(&g); }
        if let Some(cols) = st.apply_cols.take() {
            g = Grid::from_cols(cols);
            let path = pick(&files, st.file_idx);
            raw = video::load(&g, &path, &cfg.start, &cfg.end, &cfg.crop);
            if st.stabilize { video::stabilize(&g, &mut raw); }
            nframes = raw.len() / (g.gw * g.gh);
            fluid = fluid::Fluid::new(&g);
            jelly = jelly::Jelly::new(&g);
            buf = vec![0u32; g.win_w * g.win_h];
            vbuf = vec![0.0f32; g.size];
            cbuf = vec![0.0f32; g.size];
        }
        if st.reload_video {
            st.reload_video = false;
            let path = pick(&files, st.file_idx);
            raw = video::load(&g, &path, &cfg.start, &cfg.end, &cfg.crop);
            if st.stabilize { video::stabilize(&g, &mut raw); }
            nframes = raw.len() / (g.gw * g.gh);
            fluid = fluid::Fluid::new(&g);
            jelly = jelly::Jelly::new(&g);
        }
        if let Some(path) = st.load_path.take() {
            let path = if path == BUILTIN_NAME { String::new() } else { path };
            video_path = path.clone();
            raw = video::load(&g, &path, &cfg.start, &cfg.end, &cfg.crop);
            if st.stabilize { video::stabilize(&g, &mut raw); }
            nframes = raw.len() / (g.gw * g.gh);
            fluid = fluid::Fluid::new(&g);
            jelly = jelly::Jelly::new(&g);
        }
        if st.font_dirty {
            st.font_dirty = false;
            if let Some(f) = families.get(st.font_idx) {
                if let Some((b, fm)) = font::resolve_bytes(f, &families) {
                    if let Some(nf) = font::UiFont::load(&fm, &families) { ui_font = nf; }
                    gui = ui::Gui::new(b);
                }
            }
        }
        if st.rescan {
            st.rescan = false;
            files = video::scan_files();
            files.retain(|f| f.rsplit('/').next().unwrap_or(f) != BUILTIN_NAME);
            files.insert(0, BUILTIN_NAME.into());
        }
        if st.save {
            st.save = false;
            let mut c = cfg.clone();
            c.theme = themes[st.theme_idx].name.to_string();
            c.cols = st.cols as usize; c.speed = st.speed; c.gain = st.gain;
            c.font_size = st.font_size as u32;
            c.font_family = families.get(st.font_idx).cloned().unwrap_or(c.font_family);
            c.ui_open = st.open; c.stabilize = st.stabilize;
            c.video = pick(&files, st.file_idx);
            config::save(&c);
        }

        window.update_with_buffer(&buf, g.win_w, g.win_h).unwrap();
        frame = frame.wrapping_add(1);
    }

    let mut c = cfg.clone();
    c.theme = themes[st.theme_idx].name.to_string();
    c.cols = st.cols as usize; c.speed = st.speed; c.gain = st.gain;
    c.font_size = st.font_size as u32;
    c.font_family = families.get(st.font_idx).cloned().unwrap_or(c.font_family);
    c.ui_open = st.open; c.stabilize = st.stabilize;
    c.video = pick(&files, st.file_idx);
    config::save(&c);
}
