<div align="center">

<img src="./screenshots/iris_theme_0.png" alt="ash theme" width="64%" />

<p>
    <a href="https://github.com/excepterr/asciifluid/releases"><img src="https://img.shields.io/github/v/release/excepterr/asciifluid?style=flat-square&color=1a3e37&labelColor=0d1117" alt="Release" /></a>
    <img src="https://img.shields.io/badge/rust-stable-eceef2?style=flat-square&logo=rust&logoColor=eceef2&labelColor=0d1117" alt="Rust" />
    <img src="https://img.shields.io/badge/made%20with-%E2%9D%A4-b52626?style=flat-square&labelColor=0d1117&logo=heart&logoColor=b52626" alt="Made with love" />
    <img src="https://img.shields.io/badge/platform-linux_%26_windows-94a3b8?style=flat-square&labelColor=0d1117" alt="Platform" />
    <img src="https://img.shields.io/badge/license-MIT-562b20?style=flat-square&labelColor=0d1117&logo=opensourceinitiative&logoColor=eceef2" alt="License" />
</p>

Real-time <b>ASCII bloom</b>: fluid smoke, jelly flower, dismemberment

A blooming rose decoded into grayscale frames is rendered as ASCII with Bayer dithering.
Your cursor paints stable-fluids smoke; when the smoke slams into the flower, the petals
deform like jelly, tear off as spinning chunks with real petal texture, and the wounds
heal back. Camera-stabilized, center-locked, wheel-zoomable, fully themeable.

<ul align="left">
  <b>Self-contained desktop app</b> — the bloom is embedded in the binary; <code>config.cfg</code> and <code>videos/</code> appear on first run<br />
  <b>Live Dear ImGui panel</b> — software-rasterized into the framebuffer (no GPU), docked right, <code>F1</code> hides it completely<br />
  <b>Your own clips</b> — drop any video into <code>videos/</code> and pick it in the panel (ffmpeg used only for custom clips)<br />
</ul>

</div>

## Installation
> [!NOTE]
> The prebuilt binaries are currently in beta. While they are fully functional and no critical bugs have been observed so far, they may still be unstable. Use them at your own risk, or build from source for the most reliable experience.

#### Option 1 (Desktop App): Download prebuilt binaries (Recommended)
The easiest way to get started is to grab the latest release for your platform.

**[Download the latest release](https://github.com/excepterr/asciimagnolia/releases)**

<details>
<summary><b>What's included?</b></summary>

- Real-time ASCII rendering of an embedded blooming-flower clip (ping-pong loop with hold at full bloom and at bud)
- Cursor-driven fluid smoke (vorticity confinement, buoyancy, diffusion)
- Jelly flower: soft-body wobble on impact, healing holes, dismemberment chunks with real petal texture
- Camera stabilization (inter-frame motion estimation, sub-pixel compensation) and flower centering
- Wheel zoom with a transient percent hint (auto-hides after 2 s)
- Live ImGui configuration panel (themes, density, speed, brightness, font, video picker, stabilize)
- Four color themes: ash, teal, coral, iris
- Bayer 4×4 ordered dithering over the ` .:-=+*#%@` charset
- OS font auto-detection (fontconfig / Windows / macOS) with anti-aliased overlay text
- Self-contained: bloom frames ship inside the binary; `config.cfg` and `videos/` are created on first launch

**Packaging for all major platforms:**
- **Linux:** `.deb`, `.rpm`, `.pkg.tar.zst`, `.AppImage`, portable `.tar.gz`
- **Windows:** installer `.exe` and portable `.zip`
</details>

#### Option 2 (Desktop App): Build from source
If you prefer to build it yourself, you will need:
- Rust toolchain
- A C++ compiler (for `imgui-sys`)
- On Linux: windowing dev packages (`libx11-dev libxkbcommon-dev libwayland-dev`)

No ffmpeg and no external video are required: the default bloom is compiled in from
`assets/bloom.bin`. ffmpeg is only invoked if you load your own clip from `videos/`.

```bash
cargo run --release
```

Fonts are auto-detected per OS (fontconfig on Linux, `C:\Windows\Fonts` on Windows,
system TTFs on macOS); override live in the panel or via `font_family` in the config.

## Controls & Screenshots

<div align="center">

| Input | Action |
|---|---|
| Mouse drag | paint fluid smoke |
| Smoke → flower | jelly wobble + petal chunks tear off |
| Wheel | zoom (percent hint, auto-hides) |
| `F1` | show / hide settings panel |
| `R` | reset smoke |
| `Esc` | quit |

</div>

<table align="center" border="0">
  <tr>
    <td align="center" width="50%">
      <img src="./screenshots/ash_theme_0.png" width="100%" /><br>
      <b>Ash</b>
    </td>
    <td align="center" width="50%">
      <img src="./screenshots/teal_theme_0.png" width="100%" /><br>
      <b>Teal</b>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="./screenshots/coral_theme_0.png" width="100%" /><br>
      <b>Coral</b>
    </td>
    <td align="center" width="50%">
      <img src="./screenshots/iris_theme_0.png" width="100%" /><br>
      <b>Iris</b>
    </td>
  </tr>
</table>

## Configuration

`config.cfg` is created next to the working directory on first launch (plus an empty
`videos/` folder for your own clips). All keys are hand-editable:

| Key | Meaning |
|---|---|
| `theme` | `ash` / `teal` / `coral` / `iris` |
| `cols` | glyph grid density (80–320 columns) |
| `speed` | playback speed of the bloom loop |
| `gain` | theme brightness multiplier |
| `font_family`, `font_size` | overlay font (percent hint) |
| `video` | custom clip path; empty = embedded bloom |
| `start`, `end`, `crop` | clip window and framing for custom videos |
| `stabilize` | inter-frame camera stabilization |
| `ui_open` | panel visible on start |

## Project layout & Tech stack
- Rust: `minifb`, `imgui-rs` (rendered in software), `rusttype`, `flate2`
- Video: embedded compressed grayscale frames; optional `ffmpeg` pipe for custom clips

```
asciimagnolia/
├── src/
│   ├── main.rs                 # entry point, window, loop, input, UI actions
│   ├── fluid.rs                # stable-fluids smoke solver (vorticity, buoyancy)
│   ├── jelly.rs                # soft-body flower: wobble, healing holes, chunks
│   ├── video.rs                # embedded bloom + optional ffmpeg decode, stabilization
│   ├── render.rs               # ASCII compose: Bayer dithering, glyph ramp
│   ├── ui.rs                   # Dear ImGui panel (themes, density, font, video)
│   ├── imgui_sw.rs             # software rasterizer for ImGui draw lists
│   ├── font.rs                 # OS font discovery + anti-aliased overlay text
│   ├── theme.rs                # ash / teal / coral / iris palettes
│   ├── config.rs               # config.cfg read/write, first-run creation
│   └── grid.rs                 # glyph grid metrics
├── assets/
│   └── bloom.bin               # compressed grayscale bloom frames (embedded)
├── videos/                     # drop-your-own-clips (created on first run)
├── screenshots/
├── .github/workflows/
│   └── release.yml             # tags → deb/rpm/pkg.tar.zst/AppImage/tar.gz + win exe/zip
├── Cargo.toml
├── Cargo.lock
├── README.md
├── LICENSE
└── .gitignore
```

## License

MIT
