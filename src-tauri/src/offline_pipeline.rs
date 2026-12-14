//! Phase 6 Integration Bridge between `nexora-pipeline` and the Tauri app (`src-tauri`).
//!
//! Responsibilities:
//! - Enforces strict offline isolation: offline mode (`Local` / `None`) NEVER falls back to `GoogleFree`.
//! - Exposes adaptive hardware profile (`Low` / `Balanced` / `High`) and recommended ML threads.
//! - Provides SHA-256 verified streaming model downloads (`model_store::finalize_verified_download`).

use crate::translate_provider::TranslateProviderId;
use nexora_pipeline::model_store::{
    compute_file_sha256, default_model_catalog, finalize_verified_download, ModelArtifact,
};
use nexora_pipeline::MachineInfo;
use serde::Serialize;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

/// Strict offline provider resolution: NEVER silently switches to `GoogleFree`.
pub fn resolve_dubbing_provider_strict(
    requested: TranslateProviderId,
    local_model_exists: bool,
) -> Result<TranslateProviderId, String> {
    match requested {
        TranslateProviderId::Local => {
            if local_model_exists {
                Ok(TranslateProviderId::Local)
            } else {
                Err("Offline Nexora-MT model is not installed. Download it first (offline mode never falls back to cloud).".to_string())
            }
        }
        TranslateProviderId::None => {
            if local_model_exists {
                Ok(TranslateProviderId::Local)
            } else {
                Ok(TranslateProviderId::None)
            }
        }
        other => Ok(other),
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct VerifiedModelStatus {
    pub id: String,
    pub display_name: String,
    pub license: String,
    pub filename: String,
    pub installed: bool,
    pub sha256_actual: Option<String>,
    pub sha256_verified: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct OfflinePipelineStatus {
    pub machine: MachineInfo,
    pub models_dir: String,
    pub models: Vec<VerifiedModelStatus>,
}

fn models_dir_for_app(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Failed to resolve app_data_dir: {e}"))?
        .join("models");
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create models dir: {e}"))?;
    Ok(dir)
}

/// Download a model file to `<dest>.part`, verify its SHA-256 digest, and atomically move to `<dest>`.
pub fn download_file_with_sha256(
    url: &str,
    dest_path: &Path,
    expected_sha256_hex: &str,
) -> Result<String, String> {
    let part_path = dest_path.with_extension("part");
    if let Some(parent) = dest_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create directory {}: {e}", parent.display()))?;
    }

    let client = reqwest::blocking::Client::builder()
        .user_agent("Nexora/2.4")
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;
    let mut resp = client
        .get(url)
        .send()
        .map_err(|e| format!("Download request failed for {url}: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!(
            "Download failed with HTTP {} for {url}",
            resp.status()
        ));
    }

    let mut out = File::create(&part_path)
        .map_err(|e| format!("Failed to create {}: {e}", part_path.display()))?;
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = resp
            .read(&mut buf)
            .map_err(|e| format!("Download stream read failed: {e}"))?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n])
            .map_err(|e| format!("Failed to write {}: {e}", part_path.display()))?;
    }
    out.flush()
        .map_err(|e| format!("Failed to flush {}: {e}", part_path.display()))?;
    drop(out);

    finalize_verified_download(&part_path, dest_path, expected_sha256_hex)
}

#[tauri::command]
pub fn get_offline_pipeline_status(app: AppHandle) -> Result<OfflinePipelineStatus, String> {
    let dir = models_dir_for_app(&app)?;
    let catalog: Vec<ModelArtifact> = default_model_catalog();
    let mut models = Vec::with_capacity(catalog.len());
    for item in catalog {
        let p = dir.join(&item.filename);
        let installed = p.is_file();
        let (sha256_actual, sha256_verified) = if installed {
            match compute_file_sha256(&p) {
                Ok(h) => {
                    let ok = if item.sha256_hex.is_empty() {
                        true
                    } else {
                        h.eq_ignore_ascii_case(&item.sha256_hex)
                    };
                    (Some(h), ok)
                }
                Err(_) => (None, false),
            }
        } else {
            (None, false)
        };
        models.push(VerifiedModelStatus {
            id: item.id,
            display_name: item.display_name,
            license: item.license,
            filename: item.filename,
            installed,
            sha256_actual,
            sha256_verified,
        });
    }
    Ok(OfflinePipelineStatus {
        machine: MachineInfo::detect(),
        models_dir: dir.to_string_lossy().into_owned(),
        models,
    })
}

#[tauri::command]
pub fn download_verified_offline_model(
    app: AppHandle,
    model_id: String,
    expected_sha256_override: Option<String>,
) -> Result<String, String> {
    let dir = models_dir_for_app(&app)?;
    let entry = default_model_catalog()
        .into_iter()
        .find(|m| m.id == model_id)
        .ok_or_else(|| format!("Unknown offline model id: {model_id}"))?;
    let expected = expected_sha256_override
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(entry.sha256_hex);
    if expected.trim().is_empty() {
        return Err(format!(
            "SHA-256 digest is required before downloading {model_id}"
        ));
    }
    let dest = dir.join(&entry.filename);
    download_file_with_sha256(&entry.url, &dest, &expected)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offline_mode_never_falls_back_to_google_free() {
        // Missing local model in Local mode MUST return Err, never GoogleFree
        let err = resolve_dubbing_provider_strict(TranslateProviderId::Local, false);
        assert!(err.is_err());

        // Missing local model in None mode stays None, never GoogleFree
        let none_res = resolve_dubbing_provider_strict(TranslateProviderId::None, false).unwrap();
        assert_eq!(none_res, TranslateProviderId::None);
        assert_ne!(none_res, TranslateProviderId::GoogleFree);

        // Installed local model in Local mode stays Local
        let ok = resolve_dubbing_provider_strict(TranslateProviderId::Local, true).unwrap();
        assert_eq!(ok, TranslateProviderId::Local);
    }
}
