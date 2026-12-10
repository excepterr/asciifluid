# ASCII Bloom — Fluid (Wallpaper Engine)

Web wallpaper version of `asciimagnolia`. It uses the same bitmap ASCII glyphs,
Bayer dithering, palettes and thresholds as `src/render.rs`/`src/theme.rs`, and a
faithful JavaScript port of `src/fluid.rs` + `src/jelly.rs` driven by a local
video clip instead of the ImGui window.

The fluid is not just decoration: like the Rust build, the video luma is passed
into the solver as a collision mask. Smoke is stopped and reflected by the
bloom, and every impact dents the jelly, opens holes and tears off chunks, so the
flower visibly breaks apart while it plays.

## Install

1. Copy this whole `wlp-ng` folder somewhere permanent.
2. Wallpaper Engine → **Create wallpaper** → **Open wallpaper from file** and pick
   `project.json` (or drop the folder into `projects/myprojects`).
3. Everything is configured from Wallpaper Engine's property panel (it comes from
   `project.json`). There is no in-app UI.

## Properties

| Property | Default | Meaning |
| --- | --- | --- |
| Theme | Ash | Ash / Teal / Coral / Iris, same palettes as the app |
| Density (columns) | 200 | Grid width, 80–320. Lower = less CPU |
| Speed | 1.5 | Video playback rate |
| Brightness | 1.0 | Scales the glyph/smoke colors (app's `gain`) |
| Zoom | 1.0 | Extra zoom on top of the app framing; wheel zooms too |
| Offset X / Y | 0 / 0 | Fine pan on top of the app framing |
| Fluid smoke | 0.6 | How much ambient smoke the fluid solver emits |
| Stabilize | true | Damps camera shake from the clip |
| FPS limit | 60 | Frame cap |
| Video file | bundled clip | Any clip picked through Wallpaper Engine |

The app's framing (`crop=900:540:190:180` in `config.cfg`) is baked into the
video sampling, so the default view matches the desktop app. The Zoom and Offset
sliders are only extra adjustments. The mouse still injects smoke and velocity,
and the mouse wheel zooms where the host forwards wheel events.

## Performance

The solver runs at up to half the character grid resolution automatically, glyph
pixels are written straight into one reusable `ImageData`, and the video is read
once per frame at grid resolution. If the wallpaper is too heavy on a weak PC,
lower **Density** first (e.g. 140) and set **FPS limit** to 30.

## Files

- `index.html` — canvas, offscreen video element.
- `wallpaper.js` — fluid, jelly, ASCII renderer, zoom and the WE property listener.
- `project.json` — Wallpaper Engine manifest and user properties.
- `preview.jpg` — thumbnail.
- `blooming_whiterose_flower_720.mp4` — bundled clip.
