<p align="center">
  <img src="docs/media/social-preview.png" alt="Nexora Preview" width="100%" />
</p>

<p align="center">
  <img src="src/assets/wordmark.png" alt="NEXORA 2.0 — Adaptive Desktop Control Environment" width="420">
</p>

<p align="center">
  <b>A free, open-source floating Dynamic Island &amp; adaptive desktop control environment for Windows 10/11.</b><br>
  Live system telemetry, GSMTC media controls, modular drag-and-drop widgets, 6 themes, and offline Persian subtitles &amp; voice dubbing — while keeping your native Windows Taskbar 100% intact.
</p>

<p align="center">
  <a href="https://github.com/thaarfknight-star/nexora/releases/latest"><b>Download</b></a> ·
  <a href="#install">Install</a> ·
  <a href="#features">Features</a> ·
  <a href="#screenshots">Screenshots</a> ·
  <a href="#themes">Themes</a> ·
  <a href="#architecture">Architecture</a> ·
  <a href="#development">Development</a> ·
  <a href="CHANGELOG.md">Changelog</a>
</p>

<p align="center">
  <a href="https://github.com/thaarfknight-star/nexora/actions/workflows/ci.yml"><img src="https://github.com/thaarfknight-star/nexora/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/thaarfknight-star/nexora/releases/latest"><img src="https://img.shields.io/github/v/release/thaarfknight-star/nexora?color=713BFF&label=release" alt="Latest release"></a>
  <a href="https://github.com/thaarfknight-star/nexora/releases"><img src="https://img.shields.io/github/downloads/thaarfknight-star/nexora/total?color=1D9E75" alt="Downloads"></a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-3C3489" alt="Windows 10 | 11">
  <img src="https://img.shields.io/badge/Tauri%20v2-Rust%20%2B%20React-534AB7" alt="Tauri v2 + Rust + React">
  <a href="LICENSE-MIT"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-6A62C9" alt="MIT OR Apache-2.0"></a>
</p>

<p align="center">
  <b>English</b> ·
  <a href="docs/readme/README.fa.md">فارسی</a>
</p>

<table>
  <tr>
    <td width="33%" valign="top">
      <b>Always at the top, never in the way</b><br>
      Dynamic Island 2.0 morphs across 7 adaptive states — Compact, Expanded, Media, System, Gaming/Focus, Notification, and Custom — without touching or hiding your Windows Taskbar.
    </td>
    <td width="33%" valign="top">
      <b>Modular Workspace &amp; 13 live widgets</b><br>
      Drag and drop cards, resize live between <code>S</code> / <code>M</code> / <code>L</code>, monitor CPU/RAM/GPU/VRAM/Battery, switch open Taskbar &amp; Tray apps, and customize everything in NEXORA Studio.
    </td>
    <td width="33%" valign="top">
      <b>Offline Persian AI &amp; privacy-first</b><br>
      Run live English-to-Persian subtitles (<code>Nexora-MT</code>) and live Persian voice dubbing (<code>Nexora-Voice</code>) right on your machine. Zero telemetry, zero tracking.
    </td>
  </tr>
</table>

## Install

Download the latest signed Windows installer from [Releases](https://github.com/thaarfknight-star/nexora/releases/latest):

- **Windows 10 / 11 (64-bit)**: run `Nexora_<version>_x64-setup.exe` (NSIS installer, recommended) or `Nexora_<version>_x64_en-US.msi`.
- No extra runtime is required — Microsoft Edge WebView2 ships with Windows 11 and installs automatically on Windows 10.
- **Auto-updates**: NEXORA checks for signed releases automatically via `tauri-plugin-updater` and updates in place while preserving your themes, layouts, and profiles.
- **Windows SmartScreen note**: Because builds are community-signed, SmartScreen may warn on a brand-new release until enough downloads accumulate (*More info → Run anyway*).

## Features

- **Dynamic Island 2.0 (7 Adaptive States)**: Automatically adapts between **Compact**, **Expanded**, **Media**, **System**, **Gaming / Focus**, **Notification**, and **Custom** modes using read-only Windows foreground & fullscreen detection (`src-tauri/src/adaptive.rs`).
- **5-View NEXORA Workspace**: Clean, focused expanded views for **Overview**, **Widgets**, **Media**, **Controls**, and **Activity**.
- **13-Widget Modular Engine**: Centralized widget registry (`src/widgets/registry.ts`) with native drag-and-drop reordering, live `S / M / L` resizing, **Focus Timer**, **Quick Notes**, **System Telemetry**, **Now Playing**, **Open Apps Carousel** (Taskbar + System Tray click-to-restore), and **AI Engine Toggles**.
- **11-Section NEXORA Studio**: Dedicated management studio featuring **Dashboard**, **Appearance**, **Visual Layout Editor** (live Compact/Expanded preview), **Widget Library**, **Behavior**, **Integrations**, **Profiles** (Minimal, Media, Gaming, Productivity + JSON Export/Import), **Performance**, **Updates**, **Extensions**, and **About**.
- **Adaptive Behavior Rules Engine**: Priority-ordered automatic rules (Fullscreen Gaming, Active Media, Manual Override) that keep distractions away during games and focus sessions.
- **Real-Time Audio Visualizer (6 Scenes, WebGL2)**: Shared WASAPI process-exclusion loopback + `rustfft` DSP streamed over typed binary Tauri Channels with Mirrored Bars, Radial Ring, Nexora Ribbon, Bass Particles, WebGL2 Aurora Fluid shader, and Compact Mini Bars ([docs/VISUALIZER.md](docs/VISUALIZER.md)).
- **Synced Lyrics (Spotify & GSMTC)**: Legal, consent-gated LRCLIB + optional Musixmatch lyrics with LRC/karaoke parsing, 1000-track offline LRU cache, slim Lyric Strip, and click-to-seek Lyrics tab ([docs/LYRICS.md](docs/LYRICS.md)).
- **Live Subtitles & Persian Dubbing**: Built-in controls for **Nexora-MT** offline English-to-Persian live subtitles and **Nexora-Voice** real-time Persian dubbing for videos, streams, and games.
- **Hardware Telemetry & GSMTC Media**: Real-time CPU, RAM, NVML GPU load/VRAM/temperature, and Windows Battery readings alongside native Windows Global System Media Transport Controls (Spotify, YouTube, browsers, and local players).
- **Redesigned System Tray**: Quick access to *Open Workspace*, *Toggle Island*, *Profiles* submenu, *Open NEXORA Studio*, and *Exit NEXORA* — keeping your native Windows Taskbar 100% intact.

## Screenshots

<table>
  <tr>
    <td width="50%"><img src="docs/media/workspace-overview-en.png" alt="NEXORA 2.0 Workspace Overview — live CPU, RAM, GPU telemetry, current media, and active apps"></td>
    <td width="50%"><img src="docs/media/workspace-widgets-en.png" alt="NEXORA 2.0 Modular Widgets — Focus Timer, Network Monitor, and Quick Notes with S/M/L resize"></td>
  </tr>
  <tr>
    <td align="center"><sub>Workspace Overview: live CPU/RAM/GPU telemetry, media &amp; open apps</sub></td>
    <td align="center"><sub>Modular Widgets: drag-and-drop Focus Timer, Network Monitor &amp; Quick Notes</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/media/workspace-controls-en.png" alt="NEXORA 2.0 Controls & AI Engines — offline Nexora-MT Live Subtitles and Nexora-Voice Persian Dubbing"></td>
    <td width="50%"><img src="docs/media/studio-layout-en.png" alt="NEXORA Studio Visual Layout Editor with live pill preview and toggleable modules"></td>
  </tr>
  <tr>
    <td align="center"><sub>Controls &amp; AI Engines: offline Nexora-MT subtitles &amp; Nexora-Voice live dubbing</sub></td>
    <td align="center"><sub>NEXORA Studio: Visual Layout Editor with live Compact/Expanded preview</sub></td>
  </tr>
</table>

## Themes

Six built-in themes with full live preview and seamless persistence across restarts:

| Theme | Style |
| --- | --- |
| **Liquid Glass** | Truly transparent `0px`-blur clear glass with edge-only specular rim highlights and optional *Desktop refraction (beta)* bezel mode |
| **Midnight** | Deep celestial indigo with soft violet elevation |
| **Graphite** | Precision minimalism dark slate (`#17181E`) with crisp borders |
| **Pure Black** | True OLED `#000000` high-contrast surface |
| **Aurora** | Cool cyan-emerald ambient glow |
| **Minimal** | Clean, airy light surface for bright daytime setups |

## Architecture

NEXORA 2.0 is built with **Tauri v2** (Rust backend + React 18 / TypeScript / Vite frontend) communicating over typed IPC commands:

| Module | Responsibility |
| --- | --- |
| `src-tauri/src/island.rs` | Floating always-on-top window sizing, centering, and smooth expand/collapse |
| `src-tauri/src/adaptive.rs` | Read-only Windows foreground app & fullscreen/game detector |
| `src-tauri/src/stats.rs` | Live CPU, RAM, NVML GPU/VRAM/Temperature, and Windows Battery telemetry |
| `src-tauri/src/media.rs` | Native Windows GSMTC now-playing metadata and transport controls |
| `src-tauri/src/wallpaper.rs` | Desktop wallpaper reader (`SPI_GETDESKWALLPAPER`) for Liquid Glass refraction beta |
| `src-tauri/src/tray.rs` | System Tray menu, Profiles submenu, Workspace & Studio launchers |
| `src-tauri/src/updater.rs` | Signed in-place auto-updater (`tauri-plugin-updater`) |
| `src/widgets/` | Centralized 13-widget registry and drag-and-drop `S/M/L` modular grid |
| `src/components/workspace/` | 5-view NEXORA Workspace (`Overview`, `Widgets`, `Media`, `Controls`, `Activity`) |
| `src/studio/` | 11-section NEXORA Studio, Visual Layout Editor, and JSON Profiles store |
| `src/adaptive/rulesEngine.ts` | Persisted priority-ordered Adaptive Behavior Rules Engine |

## Development

**Prerequisites:** Node.js 18+, Rust (stable), and the [Tauri v2 Windows prerequisites](https://v2.tauri.app/start/prerequisites/).

```bash
git clone https://github.com/thaarfknight-star/nexora.git
cd nexora
npm install

npm run tauri dev     # run in development mode
npm run build         # type-check (tsc) and build frontend (vite)
npm run tauri build   # build Windows NSIS (.exe) & MSI installers
```

Every pull request is gated by GitHub Actions on `windows-latest` (`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `tsc`, and `vite build`).

## Privacy & Security

NEXORA runs locally on your PC, collects **no usage telemetry**, and never uploads your screen, audio, or personal notes. It connects to the internet only:

- to check GitHub Releases for signed app updates (can be triggered manually or disabled in Studio → *Updates*),
- to download optional offline subtitle/dubbing models when you explicitly install them, or
- if you explicitly switch Live Subtitles to an online translation provider.

## Contributors

<table>
  <tr>
    <td align="center" width="200">
      <a href="https://github.com/thaarfknight-star">
        <img src="https://github.com/thaarfknight-star.png?size=96" width="72" height="72" alt="thaarfknight-star"><br>
        <b>thaarfknight-star</b>
      </a><br>
      <sub>Creator &amp; Maintainer</sub>
    </td>
    <td align="center" width="200">
      <a href="https://github.com/apps/gemini-code-assist">
        <img src="https://www.gstatic.com/lamda/images/gemini_sparkle_v002_d4735304ff6292a690345.svg" width="72" height="72" alt="Gemini"><br>
        <b>Gemini</b>
      </a><br>
      <sub>AI Co-Developer</sub>
    </td>
  </tr>
</table>

## License

Dual-licensed under either:

- **MIT License** ([LICENSE-MIT](LICENSE-MIT))
- **Apache License, Version 2.0** ([LICENSE-APACHE](LICENSE-APACHE))

at your option (`MIT OR Apache-2.0`). See [COPYRIGHT](COPYRIGHT) and [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md) for third-party notices.

<p align="center">
  <a href="https://github.com/thaarfknight-star/nexora/stargazers"><img src="docs/media/star-history.svg" alt="NEXORA Star History" width="680"></a>
</p>

---

## More Open-Source Apps by Me

| App | Description |
| --- | --- |
| **[Nodera](https://github.com/thaarfknight-star/nodera)** | Open-source 2D/3D network topology, CAD drafting & CCTV FOV planner (Visio alternative in Rust + WebGL2) |
| **[Notera](https://github.com/thaarfknight-star/notera)** | Fast, 100% offline-first encrypted OneNote alternative for Windows with Surface Pen & SQLite FTS5 |
