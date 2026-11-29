//! Read-only Windows foreground application & fullscreen detector for
//! NEXORA 2.0's Adaptive Behavior Engine and Gaming/Focus Island mode.
//!
//! Never steals focus, never modifies window styles, and never interferes
//! with the Windows Taskbar or fullscreen games.

use serde::Serialize;

#[derive(Debug, Clone, Default, Serialize)]
pub struct ForegroundContext {
    /// Executable file name (lowercase), e.g. `"eldenring.exe"` or `"chrome.exe"`.
    pub process_name: String,
    /// Foreground window title (trimmed).
    pub window_title: String,
    /// True when the foreground window covers the entire monitor bounds
    /// (excluding Windows shell desktop windows like `explorer.exe`).
    pub is_fullscreen: bool,
    /// True when the foreground process matches common game launchers/engines
    /// or known game binaries.
    pub is_likely_game: bool,
}

/// Pure check: does `win` cover the full monitor rectangle `mon` (within a
/// 2px tolerance for borderless fullscreen windows)?
pub fn rect_is_fullscreen(win: (i32, i32, i32, i32), mon: (i32, i32, i32, i32)) -> bool {
    let (wl, wt, wr, wb) = win;
    let (ml, mt, mr, mb) = mon;
    let mon_w = mr - ml;
    let mon_h = mb - mt;
    if mon_w <= 0 || mon_h <= 0 {
        return false;
    }
    wl <= ml + 2 && wt <= mt + 2 && wr >= mr - 2 && wb >= mb - 2
}

/// Pure check: returns true if this foreground window is the Windows desktop
/// shell itself (which always spans the full monitor and is NOT a fullscreen app).
pub fn is_shell_desktop_window(title: &str, process_name: &str) -> bool {
    let proc_low = process_name.to_ascii_lowercase();
    let title_low = title.trim().to_ascii_lowercase();
    matches!(
        proc_low.as_str(),
        "explorer.exe" | "shellexperiencehost.exe" | "searchhost.exe" | "nexora.exe"
    ) && (title_low.is_empty() || title_low == "program manager" || proc_low == "nexora.exe")
}

/// Heuristic detector for common Windows games / Unreal / Unity / DirectX titles
/// when running fullscreen or matching well-known game executables.
pub fn is_likely_game_process(process_name: &str, is_fullscreen: bool) -> bool {
    let p = process_name.to_ascii_lowercase();
    if p.is_empty() {
        return false;
    }
    const KNOWN_NON_GAMES: &[&str] = &[
        "chrome.exe",
        "msedge.exe",
        "firefox.exe",
        "brave.exe",
        "opera.exe",
        "code.exe",
        "devenv.exe",
        "explorer.exe",
        "vlc.exe",
        "mpv.exe",
        "spotify.exe",
        "discord.exe",
        "telegram.exe",
        "obs64.exe",
        "windowsterminal.exe",
        "nexora.exe",
    ];
    if KNOWN_NON_GAMES.contains(&p.as_str()) {
        return false;
    }
    if p.contains("-win64-shipping.exe")
        || p.contains("valorant")
        || p.contains("cs2.exe")
        || p.contains("dota2.exe")
        || p.contains("eldenring")
        || p.contains("cyberpunk")
        || p.contains("gta5")
        || p.contains("fortnite")
        || p.contains("r5apex")
        || p.contains("minecraft")
        || p.contains("javaw.exe")
        || p.contains("overwatch")
        || p.contains("league of legends")
    {
        return true;
    }
    // Any other non-browser/non-editor fullscreen app is treated as likely game/focus
    is_fullscreen
}

pub fn current_foreground_context() -> ForegroundContext {
    #[cfg(target_os = "windows")]
    {
        win::read_foreground_context()
    }
    #[cfg(not(target_os = "windows"))]
    {
        ForegroundContext::default()
    }
}

#[cfg(target_os = "windows")]
mod win {
    use super::*;
    use windows::core::PWSTR;
    use windows::Win32::Foundation::{CloseHandle, HWND, RECT};
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId,
    };

    fn exe_name_for_hwnd(hwnd: HWND) -> String {
        let mut pid: u32 = 0;
        unsafe {
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
        }
        if pid == 0 {
            return String::new();
        }
        let Ok(handle) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) })
        else {
            return String::new();
        };
        let mut buf = [0u16; 512];
        let mut size = buf.len() as u32;
        let ok = unsafe {
            QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                PWSTR(buf.as_mut_ptr()),
                &mut size,
            )
        }
        .is_ok();
        let _ = unsafe { CloseHandle(handle) };
        if !ok || size == 0 {
            return String::new();
        }
        let path = String::from_utf16_lossy(&buf[..(size as usize).min(buf.len())]);
        path.rsplit(['\\', '/'])
            .next()
            .unwrap_or("")
            .to_ascii_lowercase()
    }

    pub fn read_foreground_context() -> ForegroundContext {
        let hwnd = unsafe { GetForegroundWindow() };
        if hwnd.0.is_null() {
            return ForegroundContext::default();
        }
        let mut title_buf = [0u16; 256];
        let len = unsafe { GetWindowTextW(hwnd, &mut title_buf) }.max(0) as usize;
        let window_title = String::from_utf16_lossy(&title_buf[..len.min(title_buf.len())])
            .trim()
            .to_string();
        let process_name = exe_name_for_hwnd(hwnd);

        let mut wrect = RECT::default();
        let got_rect = unsafe { GetWindowRect(hwnd, &mut wrect) }.is_ok();
        let mut is_fullscreen = false;
        if got_rect && !is_shell_desktop_window(&window_title, &process_name) {
            let hmon = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
            if !hmon.0.is_null() {
                let mut mi = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if unsafe { GetMonitorInfoW(hmon, &mut mi) }.as_bool() {
                    let m = mi.rcMonitor;
                    is_fullscreen = rect_is_fullscreen(
                        (wrect.left, wrect.top, wrect.right, wrect.bottom),
                        (m.left, m.top, m.right, m.bottom),
                    );
                }
            }
        }

        let is_likely_game = is_likely_game_process(&process_name, is_fullscreen);
        ForegroundContext {
            process_name,
            window_title,
            is_fullscreen,
            is_likely_game,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fullscreen_detection_handles_exact_and_borderless_rects() {
        assert!(rect_is_fullscreen((0, 0, 1920, 1080), (0, 0, 1920, 1080)));
        assert!(rect_is_fullscreen((-1, -1, 1921, 1081), (0, 0, 1920, 1080)));
        assert!(!rect_is_fullscreen(
            (100, 100, 1400, 900),
            (0, 0, 1920, 1080)
        ));
        assert!(!rect_is_fullscreen((0, 0, 1920, 1040), (0, 0, 1920, 1080)));
    }

    #[test]
    fn desktop_shell_is_never_classified_as_fullscreen_app() {
        assert!(is_shell_desktop_window("Program Manager", "explorer.exe"));
        assert!(is_shell_desktop_window("", "explorer.exe"));
        assert!(is_shell_desktop_window("Nexora", "nexora.exe"));
        assert!(!is_shell_desktop_window("Elden Ring", "eldenring.exe"));
    }

    #[test]
    fn game_heuristic_excludes_browsers_and_matches_games() {
        assert!(!is_likely_game_process("chrome.exe", true));
        assert!(!is_likely_game_process("code.exe", true));
        assert!(is_likely_game_process("eldenring.exe", false));
        assert!(is_likely_game_process("Game-Win64-Shipping.exe", false));
        assert!(is_likely_game_process("customgame.exe", true));
    }
}
