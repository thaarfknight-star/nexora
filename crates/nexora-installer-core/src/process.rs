//! Gracefully close running app processes (WM_CLOSE, then TerminateProcess after timeout).

use std::path::Path;

#[cfg(windows)]
pub fn close_running_process(exe_name: &str, timeout_ms: u64) {
    use std::time::{Duration, Instant};
    use windows::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM, WPARAM};
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowThreadProcessId, PostMessageW, WM_CLOSE,
    };

    let target_lower = exe_name.to_ascii_lowercase();
    let find_pids = || -> Vec<u32> {
        let mut pids = Vec::new();
        unsafe {
            let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
                return pids;
            };
            let mut entry = PROCESSENTRY32W {
                dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            if Process32FirstW(snap, &mut entry).is_ok() {
                loop {
                    let len = entry
                        .szExeFile
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(entry.szExeFile.len());
                    let name =
                        String::from_utf16_lossy(&entry.szExeFile[..len]).to_ascii_lowercase();
                    if name == target_lower {
                        pids.push(entry.th32ProcessID);
                    }
                    if Process32NextW(snap, &mut entry).is_err() {
                        break;
                    }
                }
            }
            let _ = CloseHandle(snap);
        }
        pids
    };

    let pids = find_pids();
    if pids.is_empty() {
        return;
    }

    // 1. Send WM_CLOSE to all top-level windows belonging to matching PIDs
    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let pids_ptr = lparam.0 as *const Vec<u32>;
        if let Some(pids) = pids_ptr.as_ref() {
            let mut win_pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut win_pid));
            if pids.contains(&win_pid) {
                let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
        BOOL(1)
    }
    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(&pids as *const Vec<u32> as isize));
    }

    // 2. Wait gracefully up to timeout_ms
    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    while Instant::now() < deadline {
        if find_pids().is_empty() {
            return;
        }
        std::thread::sleep(Duration::from_millis(150));
    }

    // 3. Force terminate any stubborn remaining instances
    for pid in find_pids() {
        unsafe {
            if let Ok(handle) = OpenProcess(PROCESS_TERMINATE, false, pid) {
                let _ = TerminateProcess(handle, 1);
                let _ = CloseHandle(handle);
            }
        }
    }
    std::thread::sleep(Duration::from_millis(250));
}

#[cfg(not(windows))]
pub fn close_running_process(_exe_name: &str, _timeout_ms: u64) {}

#[cfg(windows)]
pub fn free_disk_space_bytes(path: &Path) -> u64 {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

    let mut check = path.to_path_buf();
    while !check.exists() {
        if let Some(p) = check.parent() {
            check = p.to_path_buf();
        } else {
            break;
        }
    }
    let h = HSTRING::from(check.as_os_str());
    let mut free_avail = 0u64;
    unsafe {
        if GetDiskFreeSpaceExW(PCWSTR(h.as_ptr()), Some(&mut free_avail), None, None).is_ok() {
            return free_avail;
        }
    }
    0
}

#[cfg(not(windows))]
pub fn free_disk_space_bytes(_path: &Path) -> u64 {
    10 * 1024 * 1024 * 1024
}
