# NEXORA Synced Lyrics Engine

NEXORA 2.1 adds a privacy-first, legal synced lyrics engine that works with **Spotify** and any **Windows GSMTC** media player without requiring any Spotify login, cookies, or web scraping.

## Architecture

| Module | Responsibility |
| --- | --- |
| `src-tauri/src/media.rs` | Reads GSMTC title, artist, album, cover art, duration, timeline position, `LastUpdatedTime`, playback rate, seek capability, and Spotify/player detection; exposes `media_seek`. |
| `src-tauri/src/lyrics/match.rs` | Unicode NFKC normalization, strips edition noise (`- Remastered 2011`, `(feat. X)`, `[Live]`, `(Deluxe)`), builds fallback queries, and scores candidates within `±2s` duration tolerance. |
| `src-tauri/src/lyrics/lrc.rs` | Full LRC & Enhanced-LRC parser: multi-timestamp lines (`[00:12.34][01:05.20]`), `[offset:]` tag, centisecond/millisecond timestamps, `<mm:ss.xx>` karaoke word tags, and pause spacers. |
| `src-tauri/src/lyrics/client.rs` | Legal primary client for **LRCLIB** (`/api/get` + `/api/search` with descriptive User-Agent and exponential backoff) plus optional **Musixmatch** fallback using the user's own API key stored in Windows Credential Manager (`keyring`). |
| `src-tauri/src/lyrics/cache.rs` | Local atomic JSON LRU cache (~1000 tracks) in `<app_data_dir>/lyrics-cache.json`, 24-hour negative cache for not-found tracks, and per-track offset memory. Works 100% offline. |
| `src/lyrics/{positionClock.ts, useLyricsEngine.ts, LyricStrip.tsx, LyricsPanel.tsx}` | Interpolated GSMTC position clock, non-click-stealing slim glass **Lyric Strip** below the compact bar, compact-bar artist replacement option, and expanded **Lyrics** tab with blurred album art and click-to-seek. |

## Privacy & Copyright

- **Explicit Consent**: Zero network requests are made until the user enables consent (either via the one-time prompt in the Lyrics tab or in Studio → *Visualizer & Lyrics*).
- **Minimal Data**: Only `artist`, `title`, `album`, and `duration` are transmitted when looking up a track.
- **Local-Only Caching**: Lyrics are cached strictly for private display on the user's own device — never redistributed, with source attribution (`LRCLIB` / `Musixmatch`) and no full-lyrics export button.
- **Typography**: Full RTL & Persian bidi support (`dir="auto"`) with `Vazirmatn` + Latin fallback.
