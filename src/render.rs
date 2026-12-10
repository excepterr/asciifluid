use crate::grid::Grid;
use crate::theme::Theme;

const GLYPHS: [[u8; 8]; 10] = [
    [0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00],
    [0x00,0x00,0x00,0x18,0x18,0x00,0x00,0x00],
    [0x00,0x18,0x18,0x00,0x00,0x18,0x18,0x00],
    [0x00,0x00,0x00,0x00,0x7E,0x00,0x00,0x00],
    [0x00,0x00,0x7E,0x00,0x00,0x7E,0x00,0x00],
    [0x00,0x18,0x18,0x7E,0x7E,0x18,0x18,0x00],
    [0x42,0x24,0x18,0x7E,0x18,0x24,0x42,0x00],
    [0x00,0x24,0x7E,0x24,0x24,0x7E,0x24,0x00],
    [0x00,0x62,0x64,0x08,0x10,0x26,0x46,0x00],
    [0x00,0x3C,0x7E,0x66,0x66,0x7E,0x3C,0x00],
];
const BAYER: [f32; 16] = [
     0.0/16.,  8.0/16.,  2.0/16., 10.0/16.,
    12.0/16.,  4.0/16., 14.0/16.,  6.0/16.,
     3.0/16., 11.0/16.,  1.0/16.,  9.0/16.,
    15.0/16.,  7.0/16., 13.0/16.,  5.0/16.,
];
fn hash01(x: u32, y: u32, f: u32) -> f32 {
    let mut h = x.wrapping_mul(374761393) ^ y.wrapping_mul(668265263) ^ f.wrapping_mul(2246822519);
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    h ^= h >> 16;
    (h & 0xFFFF) as f32 / 65535.0
}
fn pick_smoke(t: &Theme, dv: f32) -> (u32, usize) {
    if dv < 0.03 { (t.bg, 0) }
    else if dv < 0.22 { (t.smoke[1], 1) }
    else if dv < 0.55 { (t.smoke[2], 2) }
    else if dv < 0.95 { (t.smoke[3], 2) }
    else { (t.smoke[4], 4) }
}

pub fn compose(g: &Grid, buf: &mut [u32], vbuf: &[f32], cbuf: &[f32], d: &[f32], t: &Theme, frame: u32) {
    for j in 1..=g.gh {
        for i in 1..=g.gw {
            let k = g.ix(i, j);
            let l = vbuf[k].max(cbuf[k]);
            let (fg, gi) = if l > 0.07 {
                let bay = BAYER[(i & 3) | ((j & 3) << 2)] - 0.5;
                let idx = (l * 9.999 + bay).clamp(1.0, 9.0) as usize;
                (t.ramp[idx], idx)
            } else {
                let n = hash01(i as u32, j as u32, frame / 3);
                pick_smoke(t, d[k] * (0.90 + 0.20 * n))
            };
            let px0 = (i - 1) * g.cell;
            let py0 = (j - 1) * g.cell;
            for yy in 0..g.cell {
                let bits = GLYPHS[gi][yy * 8 / g.cell];
                let base = (py0 + yy) * g.win_w + px0;
                for xx in 0..g.cell {
                    buf[base + xx] = if bits & (0x80 >> (xx * 8 / g.cell)) != 0 { fg } else { t.bg };
                }
            }
        }
    }
}
