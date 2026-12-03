#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use nexora_installer_core::engine::{
    default_install_dir, perform_install, perform_uninstall, InstallOptions, UninstallOptions,
};
use nexora_installer_core::payload::verify_payload_seal;
use nexora_installer_core::process::free_disk_space_bytes;
use nexora_installer_core::registry::read_installed_version;
use nexora_installer_core::{detect_setup_mode, nexora_spec, parse_cli_args, SetupMode};
use serde::Serialize;
use std::path::PathBuf;
use std::process::Command;
use tauri::{AppHandle, Emitter};

static EMBEDDED_PAYLOAD: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/payload.bin"));

#[derive(Debug, Clone, Serialize)]
struct SetupContext {
    app_name: String,
    bundled_version: String,
    installed_version: Option<String>,
    mode: SetupMode,
    install_dir: String,
    required_bytes: u64,
    free_bytes: u64,
    default_desktop: bool,
    default_autostart: bool,
    arch: String,
}

#[derive(Debug, Clone, Serialize)]
struct ProgressEvent {
    percent: u8,
    step: String,
}

#[cfg(windows)]
fn open_reg() -> nexora_installer_core::registry::WindowsHkcuRegistry {
    nexora_installer_core::registry::WindowsHkcuRegistry
}

#[cfg(not(windows))]
fn open_reg() -> nexora_installer_core::registry::MockRegistry {
    nexora_installer_core::registry::MockRegistry::default()
}

fn current_exe_path() -> PathBuf {
    std::env::current_exe().unwrap_or_else(|_| PathBuf::from("Nexora-Setup.exe"))
}

fn build_context() -> SetupContext {
    let spec = nexora_spec();
    let cli = parse_cli_args(std::env::args());
    let reg = open_reg();
    let installed = read_installed_version(&reg, &spec.uninstall_key);
    let installed_ver = installed.as_ref().map(|(v, _)| v.clone());
    let bundled_ver = env!("CARGO_PKG_VERSION").to_string();
    let mode = detect_setup_mode(&cli, installed_ver.as_deref(), &bundled_ver);

    let install_dir = cli
        .install_dir
        .or_else(|| {
            installed
                .as_ref()
                .map(|(_, d)| PathBuf::from(d))
                .filter(|p| !p.as_os_str().is_empty())
        })
        .unwrap_or_else(|| default_install_dir(&spec.app_name));

    let required_bytes = verify_payload_seal(EMBEDDED_PAYLOAD)
        .map(|m| m.total_uncompressed_bytes)
        .unwrap_or(10 * 1024 * 1024);
    let free_bytes = free_disk_space_bytes(&install_dir);

    SetupContext {
        app_name: spec.app_name,
        bundled_version: bundled_ver,
        installed_version: installed_ver,
        mode,
        install_dir: install_dir.to_string_lossy().into_owned(),
        required_bytes,
        free_bytes,
        default_desktop: !cli.no_desktop,
        default_autostart: !cli.no_autostart,
        arch: std::env::consts::ARCH.to_string(),
    }
}

#[tauri::command]
fn get_setup_context() -> SetupContext {
    build_context()
}

#[tauri::command]
async fn pick_install_dir(current: String) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || {
        rfd::FileDialog::new()
            .set_directory(&current)
            .pick_folder()
            .map(|p| p.to_string_lossy().into_owned())
    })
    .await
    .ok()
    .flatten()
}

#[tauri::command]
fn check_disk_space(path: String) -> u64 {
    free_disk_space_bytes(&PathBuf::from(path))
}

#[tauri::command]
async fn run_install(
    app: AppHandle,
    install_dir: String,
    start_menu_shortcut: bool,
    desktop_shortcut: bool,
    autostart: bool,
    launch_after: bool,
) -> Result<(), String> {
    let opts = InstallOptions {
        install_dir: PathBuf::from(install_dir),
        start_menu_shortcut,
        desktop_shortcut,
        autostart,
        launch_after,
    };
    let setup_exe = current_exe_path();
    tauri::async_runtime::spawn_blocking(move || {
        let spec = nexora_spec();
        let mut reg = open_reg();
        perform_install(
            &spec,
            EMBEDDED_PAYLOAD,
            &setup_exe,
            &opts,
            &mut reg,
            |pct, step| {
                let _ = app.emit(
                    "setup://progress",
                    ProgressEvent {
                        percent: pct,
                        step: step.to_string(),
                    },
                );
            },
        )
    })
    .await
    .map_err(|e| format!("install thread error: {e}"))?
}

#[tauri::command]
async fn run_uninstall(
    app: AppHandle,
    install_dir: String,
    remove_user_data: bool,
) -> Result<(), String> {
    let opts = UninstallOptions {
        install_dir: PathBuf::from(install_dir),
        remove_user_data,
    };
    tauri::async_runtime::spawn_blocking(move || {
        let spec = nexora_spec();
        let mut reg = open_reg();
        perform_uninstall(&spec, &opts, &mut reg, |pct, step| {
            let _ = app.emit(
                "setup://progress",
                ProgressEvent {
                    percent: pct,
                    step: step.to_string(),
                },
            );
        })
    })
    .await
    .map_err(|e| format!("uninstall thread error: {e}"))?
}

fn maybe_relaunch_from_temp_for_uninstall(cli: &nexora_installer_core::CliArgs) -> bool {
    if !cli.uninstall || cli.relaunched_from_temp {
        return false;
    }
    let exe = current_exe_path();
    let temp_copy =
        std::env::temp_dir().join(format!("nodera-uninstall-{}.exe", std::process::id()));
    if std::fs::copy(&exe, &temp_copy).is_ok() {
        let mut cmd = Command::new(&temp_copy);
        cmd.arg("--uninstall").arg("--from-temp");
        if cli.silent {
            cmd.arg("--silent");
        }
        if cli.remove_data {
            cmd.arg("--remove-data");
        }
        if let Some(dir) = &cli.install_dir {
            cmd.arg("--dir").arg(dir);
        }
        if cmd.spawn().is_ok() {
            return true;
        }
    }
    false
}

fn main() {
    let cli = parse_cli_args(std::env::args());

    // Self-copy to %TEMP% during --uninstall so the installer can cleanly delete its own folder
    if maybe_relaunch_from_temp_for_uninstall(&cli) {
        std::process::exit(0);
    }

    // Silent / headless CLI mode (/S or --silent)
    if cli.silent {
        let spec = nexora_spec();
        let mut reg = open_reg();
        let res = if cli.uninstall {
            let dir = cli
                .install_dir
                .or_else(|| {
                    read_installed_version(&reg, &spec.uninstall_key).map(|(_, d)| PathBuf::from(d))
                })
                .unwrap_or_else(|| default_install_dir(&spec.app_name));
            perform_uninstall(
                &spec,
                &UninstallOptions {
                    install_dir: dir,
                    remove_user_data: cli.remove_data,
                },
                &mut reg,
                |_, _| {},
            )
        } else {
            let dir = cli
                .install_dir
                .or_else(|| {
                    read_installed_version(&reg, &spec.uninstall_key).map(|(_, d)| PathBuf::from(d))
                })
                .unwrap_or_else(|| default_install_dir(&spec.app_name));
            perform_install(
                &spec,
                EMBEDDED_PAYLOAD,
                &current_exe_path(),
                &InstallOptions {
                    install_dir: dir,
                    start_menu_shortcut: true,
                    desktop_shortcut: !cli.no_desktop,
                    autostart: !cli.no_autostart,
                    launch_after: cli.update,
                },
                &mut reg,
                |_, _| {},
            )
        };
        if let Err(err) = res {
            eprintln!("Silent setup error: {err}");
            std::process::exit(1);
        }
        std::process::exit(0);
    }

    let _ = tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            get_setup_context,
            pick_install_dir,
            check_disk_space,
            run_install,
            run_uninstall,
        ])
        .run(tauri::generate_context!());
}
