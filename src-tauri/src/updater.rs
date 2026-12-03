//! Custom Ed25519 + SHA-256 verified update engine powered by `nexora-installer-core`,
//! handing off to unified `Nexora-Setup.exe --update` after deterministic pre-exit cleanup.

use futures_util::StreamExt;
use nexora_installer_core::{
    crypto::{sha256_file_hex, verify_minisign_file},
    is_newer_version,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Write;
use std::process::Command;
use tauri::{AppHandle, Emitter};

/// Rolling update feed URL hosted on GitHub Releases.
pub const UPDATE_FEED_URL: &str =
    "https://github.com/thaarfknight-star/nexora/releases/download/update-feed/update-feed.json";

/// Embedded Ed25519 minisign public key (matches GitHub Actions TAURI_SIGNING_PRIVATE_KEY).
pub const EMBEDDED_PUBKEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEZCMEZENDMxOEFFNjgxMDMKUldRRGdlYUtNZFFQKzAydWJkOFNLZ3NVWXRiZDh4Kyt3SUJ4QUh6N3hrZUE1ZVZGbGlhcTBIdlEK";

/// Event emitted while an update downloads.
pub const PROGRESS_EVENT: &str = "update-progress";

/// Progress payload for the [`PROGRESS_EVENT`] event.
#[derive(Debug, Clone, Serialize)]
pub struct UpdateProgress {
    pub downloaded: u64,
    pub total: Option<u64>,
}

/// What `check_updates` returns to the UI.
#[derive(Debug, Clone, Serialize)]
pub struct UpdateInfo {
    pub current_version: String,
    pub update_available: bool,
    pub available_version: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize)]
struct UpdateFeedPlatform {
    url: String,
    signature: String,
    #[serde(default)]
    sha256: Option<String>,
}

#[derive(Debug, Deserialize)]
struct UpdateFeed {
    version: String,
    #[serde(default)]
    notes: Option<String>,
    platforms: HashMap<String, UpdateFeedPlatform>,
}

pub fn current_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

async fn fetch_feed() -> Result<UpdateFeed, String> {
    let client = reqwest::Client::builder()
        .user_agent("Nexora-Updater/2.2")
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;
    let resp = client
        .get(UPDATE_FEED_URL)
        .send()
        .await
        .map_err(|e| format!("Failed to reach update feed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("Update feed returned HTTP {}", resp.status()));
    }
    resp.json::<UpdateFeed>()
        .await
        .map_err(|e| format!("Invalid update feed JSON: {e}"))
}

/// Check the rolling `update-feed.json` and compare semver.
pub async fn check(_app: AppHandle) -> Result<UpdateInfo, String> {
    let current = current_version();
    let feed = fetch_feed().await?;
    let remote = feed.version.trim_start_matches('v').to_string();
    if is_newer_version(&current, &remote) {
        Ok(UpdateInfo {
            current_version: current,
            update_available: true,
            available_version: Some(remote),
            notes: feed.notes,
        })
    } else {
        Ok(UpdateInfo {
            current_version: current,
            update_available: false,
            available_version: None,
            notes: None,
        })
    }
}

/// Download `Nexora-<ver>-setup.exe` to `%TEMP%`, verify SHA-256 + Ed25519 minisign
/// signature, run deterministic pre-exit cleanup, and launch `Nexora-Setup.exe --update`.
pub async fn download_and_install(app: AppHandle) -> Result<(), String> {
    let current = current_version();
    let feed = fetch_feed().await?;
    let remote = feed.version.trim_start_matches('v').to_string();
    if !is_newer_version(&current, &remote) {
        return Err("No update is available.".to_string());
    }

    let platform = feed
        .platforms
        .get("windows-x86_64")
        .or_else(|| feed.platforms.get("windows-x86_64-nsis"))
        .ok_or_else(|| "No Windows x86_64 installer found in update feed.".to_string())?;

    if platform.signature.trim().is_empty() {
        return Err("Refusing to install unsigned update package.".to_string());
    }

    let client = reqwest::Client::builder()
        .user_agent("Nexora-Updater/2.2")
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let resp = client
        .get(&platform.url)
        .send()
        .await
        .map_err(|e| format!("Update download failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!(
            "Installer download returned HTTP {}",
            resp.status()
        ));
    }

    let total = resp.content_length();
    let temp_setup = std::env::temp_dir().join(format!("Nexora-{remote}-setup.exe"));
    let mut file = std::fs::File::create(&temp_setup)
        .map_err(|e| format!("Failed to create temp installer: {e}"))?;

    let mut downloaded: u64 = 0;
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let bytes = chunk.map_err(|e| format!("Download stream error: {e}"))?;
        file.write_all(&bytes)
            .map_err(|e| format!("Failed writing installer: {e}"))?;
        downloaded += bytes.len() as u64;
        let _ = app.emit(PROGRESS_EVENT, UpdateProgress { downloaded, total });
    }
    drop(file);

    if let Some(expected_sha) = &platform.sha256 {
        let actual_sha = sha256_file_hex(&temp_setup)
            .map_err(|e| format!("SHA-256 verification failed: {e}"))?;
        if !actual_sha.eq_ignore_ascii_case(expected_sha.trim()) {
            let _ = std::fs::remove_file(&temp_setup);
            return Err("Downloaded installer SHA-256 mismatch — aborted.".to_string());
        }
    }

    if let Err(err) = verify_minisign_file(&temp_setup, &platform.signature, EMBEDDED_PUBKEY) {
        let _ = std::fs::remove_file(&temp_setup);
        return Err(format!("Signature verification failed — aborted: {err}"));
    }

    prepare_for_update_exit("custom-updater-handoff");
    Command::new(&temp_setup)
        .arg("--update")
        .spawn()
        .map_err(|e| format!("Failed to launch Nexora Setup: {e}"))?;

    app.cleanup_before_exit();
    std::process::exit(0);
}

/// Canonical pre-exit cleanup stage order before installer handoff or shutdown.
pub const EXIT_CLEANUP_STAGES: [&str; 4] = [
    "restore_taskbar",
    "stop_watchdog",
    "shutdown_translator",
    "exit",
];

/// Runs the deterministic pre-exit sequence before an installer runs:
/// 1. Restore taskbar (always first for desktop safety)
/// 2. Stop & reap watchdog child (2 s bounded wait)
/// 3. Stop Live Translate & kill any `whisper-server.exe` child synchronously
/// 4. Log each stage with elapsed ms to `diagnostics.rs`
pub fn prepare_for_update_exit(reason: &str) {
    let t0 = std::time::Instant::now();
    crate::diagnostics::log("updater-exit", &format!("start reason={reason}"));

    let restored = crate::watchdog::restore_taskbar();
    crate::diagnostics::log(
        "updater-exit",
        &format!(
            "stage={} restored={restored} elapsed_ms={}",
            EXIT_CLEANUP_STAGES[0],
            t0.elapsed().as_millis()
        ),
    );

    crate::watchdog::stop_watchdog_with_timeout(std::time::Duration::from_secs(2));
    crate::diagnostics::log(
        "updater-exit",
        &format!(
            "stage={} elapsed_ms={}",
            EXIT_CLEANUP_STAGES[1],
            t0.elapsed().as_millis()
        ),
    );

    crate::translator::shutdown_engine();
    crate::diagnostics::log(
        "updater-exit",
        &format!(
            "stage={} elapsed_ms={}",
            EXIT_CLEANUP_STAGES[2],
            t0.elapsed().as_millis()
        ),
    );

    crate::diagnostics::log(
        "updater-exit",
        &format!(
            "stage={} elapsed_ms={}",
            EXIT_CLEANUP_STAGES[3],
            t0.elapsed().as_millis()
        ),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exit_cleanup_stages_keep_taskbar_restore_first_and_exit_last() {
        assert_eq!(EXIT_CLEANUP_STAGES[0], "restore_taskbar");
        assert_eq!(EXIT_CLEANUP_STAGES[1], "stop_watchdog");
        assert_eq!(EXIT_CLEANUP_STAGES[2], "shutdown_translator");
        assert_eq!(EXIT_CLEANUP_STAGES[3], "exit");
    }
}
