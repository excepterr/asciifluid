pub struct AtlasTex { pub w: usize, pub h: usize, pub rgba: Vec<u8> }

impl AtlasTex {
    pub fn from_ctx(ctx: &mut imgui::Context) -> Self {
        let t = ctx.fonts().build_rgba32_texture();
        AtlasTex { w: t.width as usize, h: t.height as usize, rgba: t.data.to_vec() }
    }
    #[inline(always)]
    fn sample(&self, u: f32, v: f32) -> (u32, u32, u32, u32) {
        let x = ((u * self.w as f32) as i32).clamp(0, self.w as i32 - 1) as usize;
        let y = ((v * self.h as f32) as i32).clamp(0, self.h as i32 - 1) as usize;
        let i = (y * self.w + x) * 4;
        (self.rgba[i] as u32, self.rgba[i + 1] as u32, self.rgba[i + 2] as u32, self.rgba[i + 3] as u32)
    }
}

pub fn render(fb: &mut [u32], fw: usize, fh: usize, dd: &imgui::DrawData, atlas: &AtlasTex) {
    if fw == 0 || fh == 0 || fb.len() < fw * fh { return }
    for dl in dd.draw_lists() {
        let vtx = dl.vtx_buffer();
        let idx = dl.idx_buffer();
        for cmd in dl.commands() {
            let (count, p) = match cmd {
                imgui::DrawCmd::Elements { count, cmd_params } => (count, cmd_params),
                _ => continue,
            };
            if count < 3 { continue }
            let cr = p.clip_rect;
            let cx0 = (cr[0].floor().max(0.0) as i64).min(fw as i64);
            let cy0 = (cr[1].floor().max(0.0) as i64).min(fh as i64);
            let cx1 = (cr[2].ceil().max(0.0) as i64).min(fw as i64);
            let cy1 = (cr[3].ceil().max(0.0) as i64).min(fh as i64);
            if cx0 >= cx1 || cy0 >= cy1 { continue }
            let clip = (cx0 as usize, cy0 as usize, cx1 as usize, cy1 as usize);
            for k in (0..count - count % 3).step_by(3) {
                let b = p.idx_offset + k;
                if b + 2 >= idx.len() { break }
                let i0 = p.vtx_offset + idx[b] as usize;
                let i1 = p.vtx_offset + idx[b + 1] as usize;
                let i2 = p.vtx_offset + idx[b + 2] as usize;
                if i0 >= vtx.len() || i1 >= vtx.len() || i2 >= vtx.len() { continue }
                tri(fb, fw, clip, &vtx[i0], &vtx[i1], &vtx[i2], atlas);
            }
        }
    }
}

#[inline]
fn tri(fb: &mut [u32], fw: usize, clip: (usize, usize, usize, usize),
       v0: &imgui::DrawVert, v1: &imgui::DrawVert, v2: &imgui::DrawVert, atlas: &AtlasTex) {
    if v0.col[3] == 0 && v1.col[3] == 0 && v2.col[3] == 0 { return }
    let (x0, y0) = (v0.pos[0], v0.pos[1]);
    let (x1, y1) = (v1.pos[0], v1.pos[1]);
    let (x2, y2) = (v2.pos[0], v2.pos[1]);
    if !x0.is_finite() || !y0.is_finite() || !x1.is_finite() || !y1.is_finite()
        || !x2.is_finite() || !y2.is_finite() { return }
    let area = (x1 - x0) * (y2 - y0) - (y1 - y0) * (x2 - x0);
    if area.abs() < 1e-6 { return }
    let inv = 1.0 / area;
    let minx = (x0.min(x1).min(x2).floor() as i64).max(clip.0 as i64).max(0);
    let miny = (y0.min(y1).min(y2).floor() as i64).max(clip.1 as i64).max(0);
    let maxx = (x0.max(x1).max(x2).ceil() as i64).min(clip.2 as i64 - 1);
    let maxy = (y0.max(y1).max(y2).ceil() as i64).min(clip.3 as i64 - 1);
    if maxx < minx || maxy < miny { return }
    let (minx, miny, maxx, maxy) = (minx as usize, miny as usize, maxx as usize, maxy as usize);

    let flat_col = v0.col == v1.col && v1.col == v2.col;
    let flat_uv = v0.uv == v1.uv && v1.uv == v2.uv;
    let (ftr, ftg, ftb, fta) = if flat_uv { atlas.sample(v0.uv[0], v0.uv[1]) } else { (255, 255, 255, 255) };

    if flat_col && flat_uv {
        let a = (fta as u32 * v0.col[3] as u32) / 255;
        if a == 0 { return }
        let sr = (v0.col[0] as u32 * ftr) / 255;
        let sg = (v0.col[1] as u32 * ftg) / 255;
        let sb = (v0.col[2] as u32 * ftb) / 255;
        let solid = (sr << 16) | (sg << 8) | sb;
        for py in miny..=maxy {
            let sy = py as f32 + 0.5;
            let row = py * fw;
            for px in minx..=maxx {
                let sx = px as f32 + 0.5;
                let w0 = ((x1 - sx) * (y2 - sy) - (y1 - sy) * (x2 - sx)) * inv;
                let w1 = ((x2 - sx) * (y0 - sy) - (y2 - sy) * (x0 - sx)) * inv;
                if w0 < 0.0 || w1 < 0.0 || w0 + w1 > 1.0 { continue }
                let i = row + px;
                if i >= fb.len() { continue }
                if a >= 255 { fb[i] = solid; continue }
                let d = fb[i];
                let iv = 255 - a;
                fb[i] = ((((sr * a + ((d >> 16) & 255) * iv) * 257) >> 16) << 16)
                    | ((((sg * a + ((d >> 8) & 255) * iv) * 257) >> 16) << 8)
                    | (((sb * a + (d & 255) * iv) * 257) >> 16);
            }
        }
        return;
    }

    for py in miny..=maxy {
        let sy = py as f32 + 0.5;
        let row = py * fw;
        for px in minx..=maxx {
            let sx = px as f32 + 0.5;
            let w0 = ((x1 - sx) * (y2 - sy) - (y1 - sy) * (x2 - sx)) * inv;
            let w1 = ((x2 - sx) * (y0 - sy) - (y2 - sy) * (x0 - sx)) * inv;
            let w2 = 1.0 - w0 - w1;
            if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 { continue }
            let (tr, tg, tb, ta) = if flat_uv { (ftr, ftg, ftb, fta) } else {
                atlas.sample(v0.uv[0] * w0 + v1.uv[0] * w1 + v2.uv[0] * w2,
                             v0.uv[1] * w0 + v1.uv[1] * w1 + v2.uv[1] * w2)
            };
            let (cr, cg, cb, ca) = if flat_col {
                (v0.col[0] as u32, v0.col[1] as u32, v0.col[2] as u32, v0.col[3] as u32)
            } else {
                ((v0.col[0] as f32 * w0 + v1.col[0] as f32 * w1 + v2.col[0] as f32 * w2) as u32,
                 (v0.col[1] as f32 * w0 + v1.col[1] as f32 * w1 + v2.col[1] as f32 * w2) as u32,
                 (v0.col[2] as f32 * w0 + v1.col[2] as f32 * w1 + v2.col[2] as f32 * w2) as u32,
                 (v0.col[3] as f32 * w0 + v1.col[3] as f32 * w1 + v2.col[3] as f32 * w2) as u32)
            };
            let a = (ta * ca) / 255;
            if a == 0 { continue }
            let i = row + px;
            if i >= fb.len() { continue }
            let sr = (cr * tr) / 255;
            let sg = (cg * tg) / 255;
            let sb = (cb * tb) / 255;
            if a >= 255 { fb[i] = (sr << 16) | (sg << 8) | sb; continue }
            let d = fb[i];
            let iv = 255 - a;
            fb[i] = ((((sr * a + ((d >> 16) & 255) * iv) * 257) >> 16) << 16)
                | ((((sg * a + ((d >> 8) & 255) * iv) * 257) >> 16) << 8)
                | (((sb * a + (d & 255) * iv) * 257) >> 16);
        }
    }
}
