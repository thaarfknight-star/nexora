# Changelog

## [2.4.1] - 2026-12-16

### Improved
- **UI/UX Craft & Accessibility Polish**: Upgraded OLED dark surface contrast tokens (`--nx-text-muted` raised for WCAG AA legibility), added inner 1px specular surface highlights, refined palette-matched scrollbars and `::selection` highlights, and enforced `color-scheme: dark`.
- **Typography & Micro-Interactions**: Applied `tabular-nums` to timers, meters, counters, and badges; tightened editorial heading tracking (`-0.015em`); added subtle tactile press feedback (`scale(0.985)`) on interactive controls.
- **Keyboard Accessibility & Reduced Motion**: Added consistent `:focus-visible` focus rings across all buttons, inputs, selects, and links, plus comprehensive `prefers-reduced-motion` hardening.

## [2.4.0] - 2026-12-14

### Simple-First 1-Click Subtitles & Live Dubbing UI
- **1-Click Quick Control Hub in Settings → Integrations**: Replaced the wall of technical accordion cards with two crystal-clear side-by-side cards (**Live Subtitles** and **Persian Live Dubbing**) featuring single-click automatic setup (installs Whisper + Persian Voice + **Nexora-MT v4** in one step), instant Start/Stop, Offline (`Nexora-MT v4`) vs. Online Free toggle, and an always-available **Test Voice** button.
- **Unified Plain-Language Audio Source**: Placed one shared **All Audio (Recommended)** vs. **Single App** selector right below the cards with a clear tip that *All Audio* works reliably with Chrome/YouTube (avoiding Chrome's separate audio-service subprocess pitfall).
- **Clean Collapsible Advanced Settings**: Moved Whisper model selection, Nexora-MT v4 management, Cloud API keys, Audio Ducking, Speech Speed, Offline Voice Cloning, and Custom Subtitle CSS into a tidy **Advanced Settings** drawer.

## [2.3.1] - 2026-12-14

### Nexora-Voice Live Dubbing Reliability Fixes
- **Native WASAPI Multimedia Playback**: Replaced legacy `PlaySoundW` primary playback with direct **WASAPI `Direction::Render`** (`EventsShared` + `autoconvert`) on the default multimedia output device (keeping `PlaySoundW` as fallback), so live dubbing works reliably even when Windows System Sounds are muted, across high-sample-rate DACs/headsets, and under Nexora's own audio session (never ducked or re-captured).
- **Standard-Rate PCM Pitch Resampling**: Replaced WAV header sample-rate mutation (`scale_wav_header_pitch`) with true linear-interpolation 16-bit PCM resampling at the original `22050 Hz` sample rate, preventing playback failures when auto-gender female voicing or voice cloning triggers.
- **No More Silent Translation/Startup Failures**: Added automatic `GoogleFree` fallback when `Local` translation is active before `nexora-mt-en-fa-v4.nxmt` is downloaded, automatic discovery of any installed Whisper model / Persian voice (including for voice clones), faster 5-second max phrase buffering, and visible UI error reporting across Download, Test Voice, Start Dubbing, and Dynamic Island quick-toggle.

## [2.3.0] - 2026-12-14

### Nexora-MT v4 Offline Translator (`.nxmt` v3: Deep-Encoder + RoPE + GQA)
- **Nexora-MT v4 Offline Model (`~57.8 MB`, Per-Row INT8)**: Upgraded the built-in offline English → Persian subtitle & dubbing translator to **Nexora-MT v4** (`12-layer` deep encoder / `2-layer` fast decoder, `d_model=512`, `8 Q heads / 4 KV heads` Grouped-Query Attention, Rotary Position Embeddings `RoPE`, `24k` ByteLevel BPE) hosted on GitHub Release `nexora-mt-v4` with fail-closed SHA-256 verification.
- **Native Pure-Rust `.nxmt` v3 Engine (`src-tauri/src/nexora_mt.rs`)**: Added full backwards-compatible `.nxmt` v3 support with interleaved RoPE and GQA (while retaining `.nxmt` v1/v2 compatibility) for fast, low-latency CPU decoding.
- **Automatic Legacy Model Cleanup**: Upgrading to or removing `Nexora-MT v4` automatically removes older `v1`/`v2`/`v3` `.nxmt` model files to reclaim disk space.

## [2.2.0] - 2026-12-03

### Unified Custom Setup & Verified Ed25519/SHA-256 Updater
- Replaced stock NSIS installer and `tauri-plugin-updater` with ONE unified `Nexora-Setup.exe` (`crates/nexora-installer-core` + `crates/nexora-setup`) matching Nexora 2.0 Near Black / Electric Indigo styling with EN/FA RTL support.
- Added sealed zstd block payload (`nexora-pack`) with master + per-file SHA-256 verification, atomic swap/rollback, legacy NSIS migration, and silent CLI (`/S`, `--update`, `--uninstall`).
- Built custom Ed25519 + SHA-256 verified updater in `src-tauri/src/updater.rs` preserving deterministic `prepare_for_update_exit` cleanup.

## [2.1.0] - 2026-12-01

### Real-Time Audio Visualizer & Synced Lyrics Engines
- **Real-Time Audio Visualizer Engine (`docs/VISUALIZER.md`)**: Added a shared Windows WASAPI loopback hub (`src-tauri/src/audio/capture.rs`, preferring process-exclusion loopback with endpoint fallback and automatic device-switch recovery), a zero-allocation 2048-pt `rustfft` DSP processor (`audio/dsp.rs`, 24/48/96 log bands, A-weighting, beat/BPM, waveform, stereo balance), and adaptive-FPS `Channel<Vec<f32>>` streaming (`audio/stream.rs`).
- **6 Themed Visualizer Scenes + WebGL2 Aurora Shader**: Added Mirrored Bars, Radial Ring (around album art), Nexora Ribbon waveform, Bass Particles, WebGL2 GLSL 300 es Aurora Fluid shader (with dither & bloom), and Compact Mini Bars — with k-means album-art palette extraction, 3s silence fade-to-idle, and `< 3 Hz` photosensitivity flash limiting (`Reduce Flashing` ON by default).
- **Synced Lyrics Engine (`docs/LYRICS.md`)**: Extended GSMTC (`media.rs`) with timeline position, duration, playback rate, Spotify/player detection, and `media_seek`. Added legal **LRCLIB** primary + optional **Musixmatch** (user API key in Credential Manager) lookup, title/artist normalization & candidate scoring, full LRC & Enhanced-LRC karaoke parser, 1000-track offline LRU cache + 24h negative cache, and per-track offset memory.
- **Lyric Strip, Lyrics Tab, & Bilingual Studio Settings**: Added a non-click-stealing glass **Lyric Strip** below the compact bar, compact artist-line mode, expanded **Lyrics** tab (blurred cover art, centered active line, click-to-seek, RTL/Persian `Vazirmatn` support), one-time privacy consent, structured `tracing` file logging (`nexora-runtime.log`), and full English/Persian Settings in NEXORA Studio.

## [2.0.1] - 2026-11-29

### UI Polish
- **Removed Hover Animations**: Removed all Dynamic Island theme hover animations (sheen sweeps, neon/aurora/sunset/midnight/forest hover pulses, and pill hover lift/scale transforms) as well as hover scale/translate motion on compact media, media control, and theme toggle buttons for a calmer, steadier interface.

## [2.0.0] - 2026-11-29

### NEXORA 2.0 — Complete Adaptive Desktop Control Environment
- **Design System & 6 Reusable Themes**: Introduced centralized design tokens (`#090A0F` Near Black, `#17181E` Graphite, `#713BFF` Electric Indigo, `#A78BFA` Soft Violet), unified motion standards (`prefers-reduced-motion`-aware), shared UI primitives, and 6 themes (**Liquid Glass**, **Midnight**, **Graphite**, **Pure Black**, **Aurora**, and **Minimal** light theme) with seamless legacy theme migration.
- **Dynamic Island 2.0 (7 Adaptive States)**: Redesigned the floating Island around 7 contextual modes (**Compact**, **Expanded**, **Media**, **System**, **Gaming / Focus**, **Notification**, and **Custom**) with a read-only Windows foreground-app & fullscreen detector (`src-tauri/src/adaptive.rs`), extended NVML GPU VRAM/temperature and Windows battery telemetry (`src-tauri/src/stats.rs`), and an instant Mode Switcher strip.
- **Modular Widget Engine & Registry**: Added a centralized 13-widget registry (`src/widgets/registry.ts`) with native drag-and-drop reordering, live `S/M/L` resizing, Quick Notes, Focus Timer, live System/Media/Engine widgets, and cross-window persistence.
- **NEXORA Workspace**: Replaced crowded expanded tabs with a clean 5-view Workspace (**Overview**, **Widgets**, **Media**, **Controls**, **Activity**).
- **NEXORA Studio & Visual Layout Editor**: Upgraded Settings into an 11-section management studio (**Dashboard**, **Appearance**, **Visual Layout Editor** with live Compact/Expanded preview, **Widget Library**, **Behavior**, **Integrations**, **Profiles** with Minimal/Media/Gaming/Productivity + JSON Export/Import, **Performance**, **Updates**, **Extensions**, and **About**).
- **Adaptive Behavior Rules Engine & Redesigned System Tray**: Added editable priority-ordered rules (Gaming, Fullscreen, Media, Manual Override) and a streamlined System Tray (`Open Workspace`, `Toggle Island`, `Profiles` submenu, `Open NEXORA Studio`, `Exit NEXORA`) while keeping the native Windows Taskbar 100% intact.


## [0.2.32] - 2026-11-27

### Bug Fixes
- **Removed Cramped Box Frames in Liquid Glass Settings**: Removed the heavy inset glass box borders around `.settings-row`, `.settings-slider-row`, `.mini-btn`, and active Settings navigation buttons in the `Liquid Glass` theme so Settings stays clean and borderless while keeping the transparent glass Dynamic Island intact.


## [0.2.31] - 2026-11-27

### What's New
- **Truly Transparent Clear Liquid Glass**: Removed all background gradients, purple/media-color glow, album-art backdrop, and backdrop blur from the `Liquid Glass` theme. The island now uses an ultra-clear `rgba(255, 255, 255, 0.02)` surface (`0px` blur, explicit transparent WebView2 `0x00000000` background) with edge-only specular rim/inner highlights, faint top-edge sheen, rim-only transparent round buttons, and shadowed crisp white icons/text so the real Windows desktop shines cleanly through.
- **Optional "Desktop refraction (beta)" Mode (Default OFF)**: Added a `Liquid Glass Style` toggle in Settings (`Clear` default vs `Clear + Desktop refraction (beta)`) backed by a new Windows wallpaper reader (`src-tauri/src/wallpaper.rs`, `SPI_GETDESKWALLPAPER` + registry fit mode) that refracts the aligned desktop wallpaper strictly inside a masked bezel ring while keeping the center 100% see-through to the real desktop.


## [0.2.30] - 2026-11-27

### What's New
- **Real Optical Liquid Glass (`src/LiquidGlass.tsx`)**: Implemented a reusable `<LiquidGlass>` component and `useLiquidGlassFilter` hook using per-element SDF convex-bezel displacement maps (cached by `w x h x radius x bezel`, rebuilt only on debounced resize) and 3-pass RGB chromatic aberration SVG filters (`S`, `0.93S`, `0.86S`) over clear `rgba(0,0,0,0.14)` refractive glass with bright specular rim and top-left/bottom-right inner highlights.
- **Refractable Internal Island Layer**: Added an internal backdrop layer inside the Liquid Glass island combining enlarged blurred album art, a dominant-media-color animated ambient gradient, and live CPU/RAM/GPU stat ribbons so circular glass playback/engine/icon buttons and stat cards genuinely refract real pixels inside Windows WebView2.
- **Liquid Glass Quality & Auto-Fallback**: Added a persisted **Liquid Glass Quality** setting (`High`: refraction + RGB chromatic aberration, `Medium`: refraction only, `Low`: clear glass rim + 1.5px blur with no SVG filter) with automatic fallback to `Low` on high GPU load or sustained frame drops, plus `prefers-reduced-motion` support.


## [0.2.29] - 2026-11-27

### What's New
- **Liquid Glass Theme Ported from Custom Design System (`blog.css`)**: Updated the `Liquid Glass` theme to use the exact translucent white glass surface (`rgba(255, 255, 255, 0.26)`), `20px` backdrop blur, crisp white border (`rgba(255, 255, 255, 0.58)`), subtle plum shadow, diagonal white light sweep on hover, dark charcoal typography (`#25252a`), and deep crimson accent (`#7f0220`).


## [0.2.28] - 2026-11-27

### What's New
- **True Optical Liquid Glass Theme Rewrite**: Replaced the old frosted-blur `Liquid Glass` theme with a real optical refractive lens shader powered by an SVG `feDisplacementMap` convex-bezel SDF map, 3-channel RGB prismatic chromatic dispersion along the curved glass rim, ultra-clear `1.5px` optical center clarity, specular prism bezel border, and live cursor-following glass glare.


## [0.2.27] - 2026-11-25

### What's New
- **Minimal Logo-Only Dynamic Island Brand**: Removed the app title and theme subtitle text from the Dynamic Island brand area, leaving a clean Nexora emblem only.
- **Open Apps Carousel (Taskbar + System Tray)**: The Dynamic Island apps strip now displays only currently open applications (visible Taskbar windows plus running System Tray GUI apps, with a subtle indicator dot for tray apps and click-to-restore) inside a smooth left/right scrollable carousel with chevron arrows and mouse-wheel scrolling.
- **Customizable Dynamic Island Buttons & Per-Engine Toggles**: Added a dedicated **Dynamic Island Buttons & Widgets** section in Settings → Island Style so users can individually show or hide Start Menu, Open Apps Carousel, System Stats, GPU Stat, Media Controls, Clock, Notifications, and each engine button separately (**Local Engine**, **Online Translation Engine**, and **Live Dubbing Engine**).
- **CPU, RAM, and GPU Icons**: Replaced plain text stat labels with custom SVG hardware logos for CPU, RAM, and GPU in both the compact Dynamic Island and the expanded Stats panel.


## [0.2.26] - 2026-11-25

### What's New
- **Custom Pure-Rust Persian Pronunciation & Ezafe Engine (`src-tauri/src/persian_g2p.rs`)**: Automatically converts numerals/currency/percentages (`$50,000`, `25%`, `2026`) into spoken Persian words, transliterates common YouTube/gaming/tech terms (`Nexora`, `YouTube`, `MrBeast`, `GPU`, `FPS`, `AI`), and inserts Persian Ezafe (`ِ`) hints on construct prepositions and nouns for noticeably more natural dubbing.
- **Offline Custom Voice Cloning Studio (Separate Male & Female Slots)**: Record a 6-second microphone sample in Settings → Engines → Live Dubbing to extract your own offline acoustic voice profile (F0 pitch + warmth/brightness timbre EQ + loudness) for Male and Female voices separately, test them immediately, and route TV series / YouTube / game dialogue directly through your cloned voices.

## [0.2.25] - 2026-11-25

### What's New
- **Offline Male / Female Speaker Detection (Music-Resilient)**: Added a pure-Rust voice-band pre-filtered YIN pitch (F0) gender detector with aperiodicity gating and hysteresis inside `src-tauri/src/dubbing.rs` so TV series, YouTube videos, and games automatically switch between Male and Female Persian dubbing voices even over background music.
- **Dual Male & Female Dubbing Voice Profiles**: Added an **Auto Male / Female Voice** toggle and separate Male/Female voice selectors in Settings → Engines → Live Dubbing, including a built-in artifact-free female vocal register profile alongside Piper Persian voices.
- **Smart Multi-Sentence Clause Splitting in `Nexora-MT`**: Upgraded `src-tauri/src/nexora_mt.rs` to split long YouTube/TED/lecture utterances on sentence boundaries (`. ! ? ;`) and translate each sentence cleanly without mid-sentence truncation.

## [0.2.24] - 2026-11-25

### What's New
- **2-Tier Stacked Game/Stream Subtitles**: Redesigned the subtitle overlay to match broadcast/game subtitles — the previous completed Persian line slides up into a dimmer top pill (`.subtitle-prev`) while the active line builds smoothly word-by-word in the main pill below (`.subtitle-box`), fading cleanly after 4 seconds of silence.
- **Named Custom Subtitle CSS Presets**: Users can now save any custom subtitle CSS under their own preset name, switch between saved presets anytime, or delete presets in Settings → Engines.

### Bug Fixes
- **Fixed Nexora-Voice v1 Piper Crash on `Amir` Voice**: Automatically strips multi-codepoint English diphthong keys (`aɪ`, `aʊ`, `ɔɪ`, `eɪ`, `oʊ`) from Piper's `phoneme_id_map` in `.onnx.json` so Windows `piper.exe` never aborts with `"aɪ" is not a single codepoint (ids=161,)`.
- **Fixed Update Changelog Modal**: When a newer version is available, the **What's New** modal now displays the **new available version** (`updateInfo.available_version`) and its actual release notes from the update feed (plus a direct Download & Install button) instead of showing the already-installed version's notes.

## [0.2.23] - 2026-11-25

### Bug Fixes & Hardening
- **Nexora-Voice v1 Windows Fixes**: Fixed Piper TTS launching on Windows by setting `current_dir` to the Piper folder and passing `--espeak_data`, surfaced Piper/playback errors in UI instead of swallowing them, defaulted `"none"` translation provider to `Nexora-MT v2` (or Google Free) so English is never fed to Persian voices, added fallback to default render loopback on older Windows 10 builds, used alternating WAV slots to avoid `PlaySoundW` locks, and added a dedicated System/Window audio source picker + per-voice install check inside the Dubbing card.
- **Flicker-Free Word-by-Word Subtitles**: Normalized punctuation and added word-overlap tracking with stable positional React keys so Whisper revisions update in place without ever rewriting sentences from word 1.
- **Dual-Layer 4-Second Silence Auto-Fade**: Added backend 4-second silence auto-clear in `translator.rs` (clearing stale cached translations after pauses) paired with smooth frontend fade-out.
- **Reliable Dynamic Island Idle Auto-Collapse**: Re-arms auto-close when leaving the top hot-zone, adds a 1.5s inactivity watchdog + `document` `mouseleave` handler so the island reliably collapses even if Windows drops hover events.
- **Debounced Custom Subtitle CSS**: Replaced per-keystroke settings writes with a 350ms debounced draft and immediate Apply & Preview.

## [0.2.22] - 2026-11-24

### What's New
- **Nexora-Voice v1 Offline Persian Live Dubbing Engine (Foundation)**: Added `src-tauri/src/dubbing.rs` with one-click SHA-256 verified Piper TTS (`2023.11.14-2`) + Persian neural voices (`fa_IR-amir-medium` & `fa_IR-gyro-medium`), support for both **Specific Window/App** and **Full System Audio** (excluding Nexora's own PID to prevent feedback), automatic Windows `ISimpleAudioVolume` audio ducking, and Settings → Engines + Dynamic Island `Engines` tab controls.
- **Word-by-Word Incremental Subtitles**: Upgraded `SubtitleOverlay` to preserve common word prefixes and reveal newly spoken/translated words smoothly word-by-word instead of rewriting sentences from scratch.
- **4-Second Silence Auto-Fade**: Subtitles now smoothly fade out after 4 seconds of silence (when video/audio stops or pauses) and reappear immediately on new speech.
- **Custom Subtitle CSS**: Added a live **Custom Subtitle CSS** editor in Settings → Engines (`subtitle_custom_css`) so users can style `.subtitle-box`, `.subtitle-original`, and `.subtitle-translated` in real time.

### Bug Fixes
- Fixed the Dynamic Island not auto-collapsing when idle by attaching hover listeners strictly to `.island-stage` (not the full transparent `.island-shell`), allowing `auto-close-timeout` to step down from `compact` to `hidden`, and arming auto-close on window `blur`.

## [0.2.21] - 2026-11-24

### What's New
- **Nexora-MT v2 Offline Model Shipped (`~50.8 MB`, Per-Row INT8)**: Upgraded the built-in offline English → Persian subtitle model to the newly trained **Nexora-MT v2** (`55M` params, 6-layer encoder / 4-layer decoder, `24k` BPE, 22 epochs, `Per-Row INT8` `.nxmt v2`) with SHA-256 verification and one-click download/update in Settings → Engines.
- **Automatic Legacy v1 Cleanup**: Upgrading to or removing `Nexora-MT v2` automatically deletes the older `nexora-mt-en-fa-v1.nxmt` file to free disk space.

### Bug Fixes
- Hardened `RMSNorm` inside `nexora-mt/train_nexora_mt_v2_colab.ipynb` to accumulate variance in FP32 to prevent T4 FP16 overflow.

## [0.2.20] - 2026-11-22

### What's New
- **Beam Search (`beam = 3`) & 3-Gram Anti-Repetition in Nexora-MT**: Upgraded `src-tauri/src/nexora_mt.rs` from greedy decoding to length-normalized Beam Search with 3-gram repetition blocking for noticeably smoother, more grammatical Persian subtitles even on `Nexora-MT v1`.
- **`.nxmt` v2 (Per-Row INT8) Engine Support & Colab Trainer**: Added backwards-compatible `.nxmt` v2 (`i8_row` per-row symmetric quantization) support to the pure-Rust engine and added `nexora-mt/train_nexora_mt_v2_colab.ipynb` (multi-source conversational/subtitle corpora, `d_model=512`, 6 enc / 4 dec, 24k BPE).
- **One-Click Update Model Button**: Added an **Update Model** button directly beside `Nexora-MT` in Settings → Engines that atomically downloads, SHA-256 verifies, and hot-reloads the offline translation model without restarting Nexora.

## [0.2.19] - 2026-11-22

### What's New
- **Separate Collapsible Engine Cards in Settings**: Split **Local Offline Translate (Whisper + Nexora-MT v1)** and **Online Live Translate (Google Translate Free / Cloud v2 / Gemini)** into two independent, collapsible accordion cards so Settings stays clean and uncluttered.
- **Dynamic Island `Engines` Tab**: Added a conditional **Engines** tab to the Dynamic Island that appears only when at least one engine is downloaded, offering one-click Start/Stop for Local and Online subtitles.
- **Free Google Translate Mode Restored**: Re-added `Google Translate (Free, no API key)` alongside Google Cloud Translation v2 and Gemini 2.5 Flash-Lite.
- **Smooth One-Shot Hover Animations & 5-Second Auto-Collapse**: All 7 theme hover animations now play once smoothly on mouse enter instead of looping endlessly, and the Dynamic Island automatically collapses back to the top edge after 5 seconds with no click or hover.

### Bug Fixes
- Fixed Local (`Nexora-MT v1`) and Online live subtitles staying stuck on "Translating..." during continuous speech by separating translation job generations from raw Whisper snapshots, keeping the previous translation visible while new words arrive, removing rate-limit sleep for local translation, and parallelizing `Nexora-MT v1` `lm_head` inference across CPU threads.

## [0.2.18] - 2026-11-22

### What's New
- **Native Offline Translator (`Nexora-MT v1`)**: Shipped our custom from-scratch English → Persian offline neural translation engine (`src-tauri/src/nexora_mt.rs`) written in 100% pure Rust with ByteLevel BPE tokenization, INT8/f16 `.nxmt` binary loading, Pre-Norm RMSNorm SwiGLU Transformer, and incremental KV-cache for low-latency CPU subtitle translation.
- **One-Click SHA-256 Verified Offline Model Download**: Published `nexora-mt-en-fa-v1.nxmt` (~26.4 MB) on GitHub Release `nexora-mt-v1` with fail-closed SHA-256 verification and added Download / Test / Remove controls directly under **Settings → Engines → Live Translate** (zero internet and zero API key required once downloaded).

### Bug Fixes
- Wired `LocalTranslateProvider` to load the resident `Nexora-MT v1` engine instead of returning an unsupported placeholder error.

## [0.2.17] - 2026-11-22

### What's New
- **Bolder Theme-Specific Island Animations**: Upgraded all 7 Dynamic Island theme entrance and hover animations with unmistakable visual signatures (Liquid Glass sheen sweep, Neon Glass dual-spectrum halo pulse, Aurora spectral wave, Sunset ember flare, Midnight starlight drift, Forest organic spring, Obsidian chrome sweep), respecting `prefers-reduced-motion`.
- **Official Live Translate Provider Architecture**: Replaced unofficial scraping endpoints (`client=gtx`, `clients5`, MyMemory) and fake browser headers with official Google Cloud Translation v2 (`X-Goog-Api-Key`) and Gemini `gemini-2.5-flash-lite` (`x-goog-api-key`) providers, plus a `Local` scaffold reserved for `Nexora-MT v1`.
- **Secure Windows Credential Manager API Keys & Test Connection**: Stored provider API keys exclusively in Windows Credential Manager via `keyring` (`windows-native`), never in `settings.json` or logs, with a per-provider **Test Connection** button.
- **Realtime Subtitle Stability, Latest-Wins & Status Badges**: Live `original` text renders immediately while translation runs on stabilized/finalized phrases with latest-wins cancellation, bounded normalized caching, rolling 3-sentence LLM context, and explicit `ok` / `pending` / `offline` / `failed` overlay badges.
- **Selectable Whisper Models & Adaptive VAD**: Added verified selectable models (`ggml-tiny.en`, `ggml-base.en`, `ggml-tiny`, `ggml-large-v3-turbo-q5_0`) with adaptive snapshot intervals, adaptive noise-floor VAD gating, and an extensible multilingual hallucination & infinite-repetition filter.
- **Privacy & Dev Evaluation**: Added first-use cloud consent (text-only, never audio), Gemini API Free Tier data-usage notice, `tests/translation-samples.json`, debug-only `evaluate_translation_samples`, and `docs/LIVE_TRANSLATE.md`.

### Bug Fixes
- Stopped treating identical-to-input translations (such as proper nouns or game terms) as translation failures.
- Stopped silently displaying untranslated original text as a successful translation when offline or failing.

## [0.2.16] - 2026-11-22

### What'''s New
- **Theme-Specific Dynamic Island Animations**: Added 7 distinct entrance and hover animations tailored to each theme (`liquid-glass`, `neon-glass`, `aurora`, `sunset`, `midnight`, `forest`, `obsidian`), respecting `prefers-reduced-motion`.
- **Live Bidirectional Theme Sync**: The Settings window now syncs its active theme immediately when switching themes from the Dynamic Island.
- **Verified Live Translate SHA-256 Digests**: Configured the real verified SHA-256 hashes for `whisper-bin-x64.zip` (`b5907`) and `ggml-tiny.bin` and pinned `MODEL_URL` to commit `5359861c739e955e79d9a303bcbc70fb988958b1`.

### Bug Fixes
- Fixed Live Translate engine download failing with `SHA-256 digest is not configured`.
- Fixed the Settings window remaining on the previous theme when switching themes in the Dynamic Island.

## [0.2.15] - 2026-11-22

### What'''s New
- **NSIS Pre-Install Process Cleanup Hook**: Added `src-tauri/windows/hooks.nsh` (`NSIS_HOOK_PREINSTALL`, which executes directly before Tauri v2'''s `CheckIfAppIsRunning`) to cleanly terminate lingering `whisper-server.exe`, `whisper-cli.exe`, and `nexora.exe` processes before overwriting files.
- **Deterministic Diagnostics-Logged Update Exit**: Added `updater::prepare_for_update_exit` (restore taskbar → stop watchdog with 2 s bounded wait → synchronously kill `whisper-server.exe` → log exit), invoked across in-app updates, tray quit, and clean exit.

### Bug Fixes
- Fixed NSIS aborting with `Failed to kill Nexora. Please close it first then try again` when updating in-app or running Setup over a running Nexora instance.

## [0.2.14] - 2026-11-22

### What'''s New
- **Opt-In Online Translation Privacy Toggle**: Added `online_translation` (default `false`) with a first-time consent prompt so speech stays 100% local unless the user explicitly opts in.
- **Single-Instance Guard & Click-Through Safety Net**: Added Windows Named Mutex single-instance protection, a 15 s frontend heartbeat click-through fallback, and `ScaleFactorChanged` re-anchoring.
- **Least-Privilege Subtitle Capability**: Split `capabilities/subtitle.json` from `default.json` and enforced `window.label()` checks on privileged commands.

### Bug Fixes
- Hardened `launch_pinned_app` against arbitrary execution via normalized `list_pinned()` allowlist validation.
- Enabled strict `csp` and `devCsp` in `tauri.conf.json`.
- Added fail-closed `sha2` SHA-256 verification (with `TODO` digest constants), atomic `.part` downloads, ZIP-bomb extraction caps, and 3-attempt ephemeral port retry for `whisper-server.exe`.
- Removed `bootstrap.py` auto-push to `main` and `git tag -f` / `push -f` from CI; wrapped Win32 `EnumWindows` callbacks in `catch_unwind`; clamped numeric settings; updated `README.md` and removed unused `offlineEngine*` i18n keys.

## [0.2.13] - 2026-11-22

### What's New
- **Local Engine Cleanup**: Removed the temporary `Qwen2.5` + `llama-server` offline translator card and backend hooks to keep Nexora lean while preparing for the custom `Nexora-MT v1` native engine.

### Bug Fixes
- **Fixed What's New Modal Stuck on `v0.2.5`**: Updated `RELEASE_NOTES` (`readonly ReleaseEntry[]`) so the post-update What's New modal always reflects the active installed version (`v0.2.13` and prior releases).

## [0.2.12] - 2026-11-22

### What's New
- **Official Tauri v2 Update Engine (ReChat Architecture)**: Rewrote Nexora's updater around `@tauri-apps/plugin-updater` with minisign signature verification (`plugins.updater.pubkey`), NSIS `installMode: "currentUser"` passive install (no UAC), live `Started/Progress/Finished` progress bar, and automatic startup update check with confirmation dialog.
- **Auto-Update Startup Toggle**: Added a toggle in **Settings → Updates** (`nexora-auto-update`, enabled by default) to control silent startup update checks.
- **CI Feed Publishing Alignment**: Updated `.github/scripts/publish.py` to stamp UTC `pub_date` and also attach `update-feed.json` to each versioned tag release.

### Bug Fixes
- Fixed updates failing to apply in `v0.2.10` by replacing the custom PowerShell handoff with official `tauri-plugin-updater` `downloadAndInstall` and cleanly shutting down Live Translate / Whisper / Llama helpers before installer launch.

## [0.2.11] - 2026-11-22

### What's New
- **100% Offline Local AI Translator Engine**: Download `llama-server.exe` (`llama.cpp` `b12627`) + `Qwen2.5-0.5B-Instruct` (`Q4_K_M`, ~468 MB) right inside **Settings → Engines** for fast, 100% offline Persian & multilingual live subtitle translation with zero internet and zero rate limits.
- **Engine Settings Gating**: Configuration options for every engine (Live Translate & Offline Translator) stay completely hidden until that engine finishes downloading and installing.

### Bug Fixes
- Fixed Live Translate displaying "Installed" and exposing controls while a model download was still in progress.
- Ensured the detached PowerShell updater cleanly stops `llama-server` alongside `whisper-server` before applying updates.

## [0.2.10] - 2026-11-22

### What's New
- **Pure Non-Interactive PowerShell Update Handoff**: Replaced `cmd.exe` + `timeout.exe` with kernel-level PowerShell `Wait-Process`, `Stop-Process`, `Start-Process -Wait`, and automatic relaunch — zero `Ctrl+C` prompts or hangs.
- **3-Provider Live Translation Fallback Chain**: Routes translations through Google `gtx` → Google `clients5` → MyMemory with a browser `User-Agent` and smart 500 ms rate-limit pacing so live word-by-word translations never stall on HTTP 429.

### Bug Fixes
- Fixed Live Translate displaying only untranslated original dialogue when rapid word-by-word updates triggered HTTP 429 rate-limiting on Google Translate.
- Fixed the detached Windows updater stalling until `Ctrl+C` was pressed.

## [0.2.9] - 2026-11-21

### What's New
- **True Word-by-Word Incremental Live Subtitles**: Replaced sentence-end chunking with a continuous rolling-window streamer that snapshots active speech every **250 ms** (starting at 300 ms), updating both the original text and translation live in place as each word is spoken.
- **Latest-Only Shared Slots (Zero Queue Backlog)**: Replaced FIFO channels with `Condvar`-backed Latest-Only slots for both Whisper and Translation so Nexora always renders the latest spoken words immediately.
- **6× Faster Whisper Encoder (`--audio-ctx 256`)**: Cuts `ggml-tiny.bin` inference time to ~35–60 ms on CPU while smoothly rolling continuous speech windows without hard resets.

### Bug Fixes
- Fixed Live Translate waiting for the end of each sentence before translating and displaying subtitles.

## [0.2.8] - 2026-11-21

### What's New
- **3-Stage Decoupled Real-Time Streaming Subtitles**: Separated WASAPI capture, Whisper inference (`-ac 512` for ~3× faster encoder), and Google Translate (with in-memory phrase cache) onto three independent threads so continuous speech flows with near-zero delay and no pauses.
- **160 ms Overlap Tail & Rapid 550–1,150 ms Chunks**: Eliminates boundary word clipping and cuts waiting time before subtitles appear.
- **Custom Native Rust Update Engine (Rewritten from Scratch)**: Streams the per-user NSIS `.exe` installer with live 0–100% progress, validates the binary header, and hands off to a hidden detached Windows apply script that waits for `nexora.exe` and Whisper to exit 100% before running `setup.exe /P`, then relaunches Nexora cleanly.

### Bug Fixes
- Permanently fixed the `Failed to kill Nexora. Please close it first then try again` NSIS abort during in-app updates.
- Eliminated remaining subtitle pauses and boundary word drops during continuous speech.

## [0.2.7] - 2026-11-21

### What's New
- **Warm Resident `whisper-server.exe` in RAM**: Keeps the `ggml-tiny.bin` model loaded in memory and sends in-memory WAV chunks over localhost HTTP (with automatic fast `whisper-cli.exe` fallback), eliminating per-sentence model reload latency.
- **2-Thread Pipelined Capture & Inference**: Separates WASAPI loopback audio capture from Whisper + translation onto concurrent threads so audio is never dropped while translating.
- **Smart VAD Pause Endpointing**: Flushes speech chunks immediately on natural 240 ms pauses (850 ms min, 2,000 ms cap) instead of waiting a fixed 3.2 seconds.
- **Persistent Keep-Alive Translation Client**: Reuses pooled HTTP/TLS connections to Google Translate (`OnceLock<reqwest::blocking::Client>` + `tcp_nodelay`).

### Bug Fixes
- Fixed multi-second live subtitle lag caused by serial capture, repeated 75 MB model cold-starts, and per-chunk TLS handshakes.
- Added bounded non-blocking channel backpressure (`try_send`) so subtitle latency never accumulates during long videos.

## [0.2.6] - 2026-11-21

### What's New
- **Pure Internal Audio Capture (No Microphone)**: Replaced PowerShell/WinMM microphone recording with native Windows WASAPI loopback — external microphone audio is never captured.
- **Two Audio Source Modes**: Choose between **System audio (all apps)** and **Specific window / app** (Windows process-tree loopback) in **Settings → Engines → Live Translate**.
- **Target Window / App Picker**: Lists currently open applications with a **Refresh** button so you can lock live subtitles onto a specific browser, video player, or game.
- **Silence Gating**: Skips Whisper transcription when captured audio is silent, reducing CPU usage and preventing silence hallucinations.

### Bug Fixes
- Fixed Live Subtitles not picking up YouTube or desktop playback audio (previously captured default microphone input instead of WASAPI render loopback).
- Removed periodic PowerShell process spawning during live audio capture for smoother streaming and instant Stop response.
- Adopted ReChat's native `@tauri-apps/plugin-updater` engine and NSIS `installMode: "currentUser"` + passive updater config (with clean `cleanup_before_exit` + `process::exit(0)` in `on_before_exit`), fixing the Windows `Failed to kill Nexora` installer abort during in-app updates.

## [0.2.5] - 2026-11-21

### What's New
- Added an automatic post-update **What's New** glassmorphic showcase modal that opens after updating Nexora to highlight new features and bug fixes.
- Added a **What's New** button inside **Settings → Updates** to review release highlights anytime in English or Persian.
- Automated structured release notes publishing from `CHANGELOG.md` to every GitHub Release and `update-feed.json`.

### Bug Fixes
- Fixed `Not Responding` UI freeze on **Start Live Subtitles** by running lazy subtitle window creation in an `async` Tauri command.
- Fixed Windows NSIS auto-updater exit timing so updates install cleanly without exiting prematurely.
- Replaced external `curl`/`powershell` downloads in Live Translate with native Rust `reqwest` streaming and `zip` extraction (smooth 0–100% progress, zero console flashes).

## [0.2.4] - 2026-11-21

### What's New
- Added the modular **Engines** hub in Settings with optional downloadable **Live Translate** speech-to-subtitle engine, version badge, update button, and custom shortcut recorder.
- Replaced static Bell and Gear PNGs with theme-adaptive SVG icons that match all 7 themes.
- Merged **Appearance** themes into **Island Style**, added Island size (`75%–115%`) and Outer glow (`0%–100% / Off`) sliders, and added a **Minimize** button to Settings.

### Bug Fixes
- Fixed left/right pill clipping at `115%` scale by widening the island canvas to `880px`.
- Disabled hover-to-open at the top screen edge so the island opens only on top handle click or global shortcut.
- Fixed startup default-theme flash by applying saved theme synchronously in `index.html`.
- Fixed Stats tab null-dereference crash (`gpu_percent`, `net_up_kbps`, `net_down_kbps`) and Settings close button (`core:window:allow-hide`).

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- Album cover art in `MediaInfo.cover_art` (`media.rs`): the session thumbnail via `GetThumbnailAsync`, returned as a `data:` URI ready for the media card `<img>`; empty when the session has no thumbnail.
- Source app icon in `MediaInfo.source_icon` (`media.rs`): the playing app's package logo via its GSMTC AUMID, returned as a `data:` URI ready for the media card `<img>`; empty when the app has no package or no logo file.

### Fixed
- Media commands no longer fail to compile on Windows: the GSMTC thumbnail stream and the icon file buffer are WinRT interfaces that are not `Send`, so they are wrapped in `AgileReference` the moment they come out of an await instead of living across one (`media.rs`); a compile-time test now pins that every async media future is `Send`.

## [0.1.0] - 2026-11-18

First public release. Nexora is a floating Dynamic Island shell for Windows 10/11
(Tauri v2 + Rust + React) with safe taskbar replacement, a Watchdog, real GSMTC
media controls, live system stats, persistent settings, a system tray, six themes,
official brand assets, and a signed auto-update engine.

### Added

- **Dynamic Island window** (`island.rs`): floating pill pinned top-center of the
  primary display; compact 420×120 px expanding to 560×340 px with an animated
  resize (~180 ms); always-on-top, transparent, frameless, draggable; starts
  compact and top-centered on launch.
- **Tabbed island UI** (`App.tsx`): expanded island with Media, Stats, and
  Settings tabs; every backend command reachable from the UI; stats poll every
  3 seconds while expanded.
- **Taskbar hide/restore** (`taskbar.rs`): real hide/restore of `Shell_TrayWnd`
  and secondary taskbars via the Win32 API; live hidden/visible status;
  idempotent `restore()` for exit and crash; `set_taskbar_hidden` command and
  `auto_hide_taskbar` setting to hide the taskbar at startup.
- **Watchdog** (`watchdog.rs`): standalone process (`--nexora-watchdog <pid>`)
  that monitors `explorer.exe` every 2 seconds and restores the taskbar the
  moment Nexora dies; the tray Quit action calls the same restore path.
  Test guide in `docs/WATCHDOG_TEST.md`.
- **System stats** (`stats.rs`): real CPU and memory via `sysinfo` (shared
  `System` behind `OnceLock`, first sample after a 200 ms warm-up, values
  clamped to 0–100).
- **Settings persistence** (`settings.rs`): settings stored in the app data
  directory with atomic writes (temp file + rename) and fallback to defaults
  on a corrupt file; theme, always-on-top, and auto-hide taskbar.
- **System tray** (`tray.rs`): real tray icon with Show/Hide and Quit menu;
  left-click toggles the island; Quit restores the taskbar before exiting.
- **GSMTC media controls** (`media.rs`): live now-playing (title, artist,
  album, source app, playback status) plus play/pause, next, and previous
  through the Windows Global System Media Transport Controls session manager;
  a fresh session per query; "No active media" without panic when nothing is
  playing; non-Windows fallback.
- **Media buttons** (`App.tsx`): Prev / Play-Pause / Next wired to the four
  media transport commands, with a second row showing album, source app, and
  playback status.
- **Six themes** (`themes.ts`, `index.css`): Obsidian (default), Liquid Glass,
  Aurora, Sunset, Midnight, and Forest; swatch picker in the Settings tab;
  selection persisted.
- **Official brand assets**: bundle icons, header emblem (28 px), and Settings
  wordmark from the Nexora brand kit; tray uses the 32×32 brand icon.
- **Auto-update engine** (`updater.rs`, `tauri-plugin-updater`): in-app update
  check, download, and install from the rolling `update-feed` release;
  `update-progress` events; signed installers (`.exe` and `.msi`, each with a
  `.sig` sidecar) verified before install.
- **IPC wiring** (`ipc.rs`, `lib.rs`): all commands registered — island
  expand/collapse, taskbar hide/restore and status, settings load/save, stats,
  tray status, media transport, update check/download/install; single setup
  closure wiring island, Watchdog, tray, and updater.
- **CI and release pipeline**: `CI` workflow (fmt, clippy with `-D warnings`,
  tests, frontend build) and `Build & Release` workflow publishing signed
  Windows installers and the update feed.
- **Dual licensing** under MIT and Apache-2.0 (`LICENSE-MIT`,
  `LICENSE-APACHE`, `COPYRIGHT`) and third-party notices
  (`THIRD_PARTY_LICENSES.md`).
- **Repository documentation** (`README.md`, `CHANGELOG.md`,
  `docs/WATCHDOG_TEST.md`).

[Unreleased]: https://github.com/thaarfknight-star/nexora/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/thaarfknight-star/nexora/releases/tag/v0.1.0
