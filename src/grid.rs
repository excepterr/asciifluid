#[derive(Clone, Copy)]
pub struct Grid {
    pub gw: usize, pub gh: usize, pub sw: usize, pub size: usize,
    pub cell: usize, pub win_w: usize, pub win_h: usize,
}
impl Grid {
    pub fn from_cols(cols: usize) -> Self {
        let (win_w, win_h) = (1200usize, 720usize);
        let cell = (win_w / cols).max(2);
        let gw = win_w / cell;
        let gh = win_h / cell;
        let sw = gw + 2;
        Self { gw, gh, sw, size: sw * (gh + 2), cell, win_w, win_h }
    }
    #[inline(always)]
    pub fn ix(&self, x: usize, y: usize) -> usize { x + y * self.sw }
}
