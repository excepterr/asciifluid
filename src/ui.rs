use crate::imgui_sw::{self, AtlasTex};
use crate::theme::Theme;
use imgui::{Condition, Context, FontSource, StyleColor, WindowFlags};
use std::borrow::Cow;

pub const PANEL_W: f32 = 320.0;
pub const PANEL_H: f32 = 404.0;
pub const PANEL_GAP: f32 = 12.0;

pub struct UiState {
    pub open: bool,
    pub cols: i32,
    pub speed: f32,
    pub gain: f32,
    pub font_size: i32,
    pub theme_idx: usize,
    pub font_idx: usize,
    pub file_idx: usize,
    pub stabilize: bool,
    pub apply_cols: Option<usize>,
    pub load_path: Option<String>,
    pub font_dirty: bool,
    pub rescan: bool,
    pub reload_video: bool,
    pub reset: bool,
    pub save: bool,
}

impl UiState {
    pub fn new(cols: usize, speed: f32, gain: f32, font_size: u32, theme_idx: usize, open: bool, stabilize: bool) -> Self {
        Self {
            open, cols: cols as i32, speed, gain, font_size: font_size as i32,
            theme_idx, font_idx: 0, file_idx: 0, stabilize,
            apply_cols: None, load_path: None, font_dirty: false,
            rescan: false, reload_video: false, reset: false, save: false,
        }
    }
}

pub struct Gui {
    ctx: Context,
    atlas: AtlasTex,
    pub panel: (f32, f32, f32, f32),
}

fn string_label(s: &String) -> Cow<'_, str> {
    Cow::Borrowed(s.as_str())
}

fn rgb(c: u32) -> [f32; 3] {
    [
        ((c >> 16) & 255) as f32 / 255.0,
        ((c >> 8) & 255) as f32 / 255.0,
        (c & 255) as f32 / 255.0,
    ]
}

impl Gui {
    pub fn new(font_bytes: Vec<u8>) -> Gui {
        let mut ctx = Context::create();
        ctx.set_ini_filename(None::<std::path::PathBuf>);
        ctx.set_log_filename(None::<std::path::PathBuf>);
        ctx.fonts().add_font(&[FontSource::TtfData {
            data: &font_bytes,
            size_pixels: 16.0,
            config: Some(imgui::FontConfig {
                glyph_ranges: imgui::FontGlyphRanges::cyrillic(),
                ..Default::default()
            }),
        }]);
        let atlas = AtlasTex::from_ctx(&mut ctx);
        Gui { ctx, atlas, panel: (0.0, 0.0, 0.0, 0.0) }
    }

    pub fn want_mouse(&self) -> bool {
        self.ctx.io().want_capture_mouse
    }

    pub fn style(&mut self, t: &Theme) {
        let a = rgb(t.accent);
        let m = |k: f32| [a[0] * k, a[1] * k, a[2] * k, 1.0];
        let s = self.ctx.style_mut();
        s.window_rounding = 0.0;
        s.frame_rounding = 4.0;
        s.grab_rounding = 3.0;
        s.window_border_size = 0.0;
        s.frame_border_size = 0.0;
        s.window_padding = [12.0, 12.0];
        s.frame_padding = [6.0, 3.0];
        s.item_spacing = [8.0, 6.0];
        s.scrollbar_size = 10.0;
        s.grab_min_size = 12.0;
        s[StyleColor::WindowBg] = [0.05, 0.045, 0.055, 0.98];
        s[StyleColor::PopupBg] = [0.07, 0.065, 0.08, 0.99];
        s[StyleColor::TitleBg] = m(0.20);
        s[StyleColor::TitleBgActive] = m(0.40);
        s[StyleColor::FrameBg] = m(0.18);
        s[StyleColor::FrameBgHovered] = m(0.32);
        s[StyleColor::FrameBgActive] = m(0.46);
        s[StyleColor::Header] = m(0.34);
        s[StyleColor::HeaderHovered] = m(0.55);
        s[StyleColor::HeaderActive] = m(0.70);
        s[StyleColor::Button] = m(0.38);
        s[StyleColor::ButtonHovered] = m(0.68);
        s[StyleColor::ButtonActive] = m(0.90);
        s[StyleColor::SliderGrab] = m(0.80);
        s[StyleColor::SliderGrabActive] = m(1.00);
        s[StyleColor::CheckMark] = m(0.95);
        s[StyleColor::Border] = m(0.35);
        s[StyleColor::ScrollbarBg] = [0.05, 0.045, 0.055, 0.7];
        s[StyleColor::ScrollbarGrab] = m(0.45);
        s[StyleColor::ScrollbarGrabHovered] = m(0.65);
        s[StyleColor::ScrollbarGrabActive] = m(0.85);
        s[StyleColor::Separator] = m(0.35);
        s[StyleColor::Text] = [0.95, 0.93, 0.95, 1.0];
        s[StyleColor::TextDisabled] = [0.66, 0.64, 0.68, 1.0];
    }

    pub fn frame(
        &mut self, st: &mut UiState, win_w: usize, win_h: usize,
        mx: f32, my: f32, left: bool, wheel: f32,
        themes: &[Theme], families: &[String], files: &[String],
    ) {
        {
            let io = self.ctx.io_mut();
            io.display_size = [win_w as f32, win_h as f32];
            io.delta_time = 1.0 / 60.0;
            io.mouse_pos = [mx, my];
            io.mouse_down = [left, false, false, false, false];
            io.mouse_wheel = wheel;
            io.mouse_wheel_h = 0.0;
        }
        let px = win_w as f32 - PANEL_W - PANEL_GAP;
        let py = PANEL_GAP;
        let mut ws = self.panel;
        {
            let ui = self.ctx.frame();
            if st.open {
                let names: Vec<String> = themes.iter().map(|t| t.name.to_string()).collect();
                let basenames: Vec<String> = files.iter().map(|f| f.rsplit('/').next().unwrap_or(f).to_string()).collect();
                let mut size = [0.0f32; 2];
                ui.window("BLOOM SETTINGS")
                    .position([px, py], Condition::Always)
                    .size([PANEL_W, PANEL_H], Condition::Always)
                    .flags(WindowFlags::NO_MOVE | WindowFlags::NO_RESIZE | WindowFlags::NO_COLLAPSE
                        | WindowFlags::NO_SAVED_SETTINGS)
                    .build(|| {
                        ui.text("DISPLAY");
                        if ui.combo("Theme", &mut st.theme_idx, &names, string_label) { st.save = true; }
                        if ui.slider("Density", 80, 320, &mut st.cols) { st.save = true; }
                        if ui.is_item_deactivated_after_edit() { st.apply_cols = Some(st.cols as usize); }
                        if ui.slider("Speed", 0.5, 3.0, &mut st.speed) { st.save = true; }
                        if ui.slider("Brightness", 0.5, 3.0, &mut st.gain) { st.save = true; }

                        ui.separator();
                        ui.text("FONT");
                        if ui.combo("Family", &mut st.font_idx, families, string_label) { st.font_dirty = true; st.save = true; }
                        if ui.slider("Size", 14, 32, &mut st.font_size) { st.save = true; }

                        ui.separator();
                        ui.text("VIDEO");
                        if ui.combo("Clip", &mut st.file_idx, &basenames, string_label) { st.save = true; }
                        if ui.button("Load clip") {
                            if let Some(p) = files.get(st.file_idx) { st.load_path = Some(p.clone()); st.save = true; }
                        }
                        ui.same_line();
                        if ui.button("Rescan") { st.rescan = true; }
                        if ui.checkbox("Stabilize", &mut st.stabilize) { st.reload_video = true; st.save = true; }

                        ui.separator();
                        if ui.button("Reset smoke") { st.reset = true; }

                        size = ui.window_size();
                    });
                ws = (px, py, size[0], size[1]);
            }
        }
        self.panel = ws;
    }

    pub fn render(&mut self, buf: &mut [u32], win_w: usize, win_h: usize) {
        let dd = self.ctx.render();
        imgui_sw::render(buf, win_w, win_h, dd, &self.atlas);
    }
}
