//! Transactional Install / Repair / Update / Uninstall / NSIS Migration engine with Rollback.

use crate::payload::extract_verified_payload;
use crate::process::close_running_process;
use crate::registry::{
    detect_legacy_nsis_uninstaller, register_file_association, register_uninstall, set_autostart,
    unregister_file_association, unregister_uninstall, FileAssocConfig, RegistryStore,
    UninstallEntry,
};
use crate::shortcuts::{
    create_shortcut, desktop_shortcut_path, notify_shell_associations_changed,
    start_menu_shortcut_path,
};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppInstallSpec {
    pub app_name: String,
    pub exe_name: String,
    pub setup_exe_name: String,
    pub publisher: String,
    pub description: String,
    pub uninstall_key: String,
    pub file_extension: Option<String>,
    pub file_prog_id: Option<String>,
    pub file_friendly_name: Option<String>,
    pub file_mime_type: Option<String>,
    pub data_dir_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallOptions {
    pub install_dir: PathBuf,
    pub start_menu_shortcut: bool,
    pub desktop_shortcut: bool,
    pub autostart: bool,
    pub launch_after: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UninstallOptions {
    pub install_dir: PathBuf,
    pub remove_user_data: bool,
}

pub fn default_install_dir(app_name: &str) -> PathBuf {
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        return PathBuf::from(local).join("Programs").join(app_name);
    }
    std::env::temp_dir().join(app_name)
}

pub fn perform_install<R, F>(
    spec: &AppInstallSpec,
    payload_bytes: &[u8],
    current_setup_exe: &Path,
    opts: &InstallOptions,
    reg: &mut R,
    mut on_progress: F,
) -> Result<(), String>
where
    R: RegistryStore,
    F: FnMut(u8, &str),
{
    on_progress(5, "Verifying sealed payload integrity...");
    let staging_dir = std::env::temp_dir().join(format!(
        "{}-staging-{}",
        spec.app_name.to_ascii_lowercase(),
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&staging_dir);

    // 1. Verify seal and extract to temp staging directory BEFORE touching target dir
    let (manifest, _) = extract_verified_payload(payload_bytes, &staging_dir, |frac, name| {
        let pct = 10 + (frac * 45.0) as u8;
        on_progress(pct, name);
    })?;

    // 2. Gracefully close running app instance
    on_progress(60, "Closing running application...");
    close_running_process(&spec.exe_name, 3500);

    // 3. Migrate legacy NSIS install silently if present
    if let Some(nsis_uninst) = detect_legacy_nsis_uninstaller(reg, &spec.uninstall_key) {
        on_progress(65, "Migrating previous NSIS installation...");
        let _ = Command::new(&nsis_uninst).arg("/S").status();
        std::thread::sleep(std::time::Duration::from_millis(600));
    }

    // 4. Atomic replacement with rollback backup
    on_progress(72, "Installing verified files...");
    fs::create_dir_all(&opts.install_dir).map_err(|e| format!("create install dir failed: {e}"))?;
    let backup_dir = opts.install_dir.join(".rollback-backup");
    let _ = fs::remove_dir_all(&backup_dir);
    let mut moved_originals: Vec<(PathBuf, PathBuf)> = Vec::new();

    let copy_result: Result<(), String> = (|| {
        for entry in &manifest.files {
            let src = staging_dir.join(&entry.rel_path);
            let dst = opts.install_dir.join(&entry.rel_path);
            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent).map_err(|e| format!("create dir failed: {e}"))?;
            }
            if dst.exists() {
                let bak = backup_dir.join(&entry.rel_path);
                if let Some(p) = bak.parent() {
                    fs::create_dir_all(p).map_err(|e| format!("create backup dir failed: {e}"))?;
                }
                fs::rename(&dst, &bak).map_err(|e| format!("backup existing file failed: {e}"))?;
                moved_originals.push((bak, dst.clone()));
            }
            fs::copy(&src, &dst).map_err(|e| format!("copy {} failed: {e}", entry.rel_path))?;
        }
        // Copy setup exe into install dir so Add/Remove Programs can invoke --uninstall
        let installed_setup = opts.install_dir.join(&spec.setup_exe_name);
        if current_setup_exe.exists() && current_setup_exe != installed_setup {
            let _ = fs::copy(current_setup_exe, &installed_setup);
        }
        Ok(())
    })();

    let _ = fs::remove_dir_all(&staging_dir);

    if let Err(err) = copy_result {
        // Roll back any replaced files
        for (bak, dst) in moved_originals {
            let _ = fs::remove_file(&dst);
            let _ = fs::rename(&bak, &dst);
        }
        let _ = fs::remove_dir_all(&backup_dir);
        return Err(format!("Install failed and was rolled back: {err}"));
    }
    let _ = fs::remove_dir_all(&backup_dir);

    // 5. Register shortcuts, autostart, uninstall entry, and file association
    on_progress(86, "Creating shortcuts and registry entries...");
    let app_exe = opts.install_dir.join(&spec.exe_name);
    let installed_setup = opts.install_dir.join(&spec.setup_exe_name);

    if opts.start_menu_shortcut {
        if let Some(sm) = start_menu_shortcut_path(&spec.app_name) {
            let _ = create_shortcut(&sm, &app_exe, &opts.install_dir, &spec.description);
        }
    }
    if opts.desktop_shortcut {
        if let Some(dt) = desktop_shortcut_path(&spec.app_name) {
            let _ = create_shortcut(&dt, &app_exe, &opts.install_dir, &spec.description);
        }
    }

    let app_exe_str = app_exe.to_string_lossy().into_owned();
    set_autostart(
        reg,
        &spec.app_name,
        if opts.autostart {
            Some(app_exe_str.as_str())
        } else {
            None
        },
    )?;

    register_uninstall(
        reg,
        &UninstallEntry {
            key_name: spec.uninstall_key.clone(),
            display_name: spec.app_name.clone(),
            display_version: manifest.version.clone(),
            publisher: spec.publisher.clone(),
            install_location: opts.install_dir.to_string_lossy().into_owned(),
            display_icon: app_exe.to_string_lossy().into_owned(),
            estimated_size_kb: ((manifest.total_uncompressed_bytes / 1024).max(1)) as u32,
            uninstall_string: format!("\"{}\" --uninstall", installed_setup.display()),
            quiet_uninstall_string: format!(
                "\"{}\" --uninstall --silent",
                installed_setup.display()
            ),
        },
    )?;

    if let (Some(ext), Some(prog_id), Some(friendly), Some(mime)) = (
        &spec.file_extension,
        &spec.file_prog_id,
        &spec.file_friendly_name,
        &spec.file_mime_type,
    ) {
        register_file_association(
            reg,
            &FileAssocConfig {
                extension: ext.clone(),
                prog_id: prog_id.clone(),
                friendly_name: friendly.clone(),
                mime_type: mime.clone(),
                exe_path: app_exe.to_string_lossy().into_owned(),
                icon_path: app_exe.to_string_lossy().into_owned(),
            },
        )?;
    }

    notify_shell_associations_changed();
    on_progress(100, "Done");

    if opts.launch_after && app_exe.exists() {
        let _ = Command::new(&app_exe).spawn();
    }
    Ok(())
}

pub fn perform_uninstall<R, F>(
    spec: &AppInstallSpec,
    opts: &UninstallOptions,
    reg: &mut R,
    mut on_progress: F,
) -> Result<(), String>
where
    R: RegistryStore,
    F: FnMut(u8, &str),
{
    on_progress(15, "Closing running application...");
    close_running_process(&spec.exe_name, 3500);

    on_progress(40, "Removing shortcuts and registry entries...");
    if let Some(sm) = start_menu_shortcut_path(&spec.app_name) {
        let _ = fs::remove_file(sm);
    }
    if let Some(dt) = desktop_shortcut_path(&spec.app_name) {
        let _ = fs::remove_file(dt);
    }
    let _ = set_autostart(reg, &spec.app_name, None);
    let _ = unregister_uninstall(reg, &spec.uninstall_key);
    if let (Some(ext), Some(prog_id)) = (&spec.file_extension, &spec.file_prog_id) {
        let _ = unregister_file_association(reg, ext, prog_id);
    }

    on_progress(70, "Removing application files...");
    if opts.install_dir.exists() {
        let _ = fs::remove_dir_all(&opts.install_dir);
    }

    if opts.remove_user_data {
        on_progress(85, "Removing user settings and data...");
        if let Some(roaming) = std::env::var_os("APPDATA") {
            let _ = fs::remove_dir_all(PathBuf::from(roaming).join(&spec.data_dir_name));
        }
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            let _ = fs::remove_dir_all(PathBuf::from(local).join(&spec.data_dir_name));
        }
    }

    notify_shell_associations_changed();
    on_progress(100, "Uninstalled");
    Ok(())
}
