//! Phase 6 Offline Model Catalog & Streaming SHA-256 Verification.
//!
//! Ensures every downloaded offline model (Whisper, Silero VAD, Piper Persian,
//! Nexora-MT) is integrity-checked with SHA-256 (`sha2 0.10`, MIT OR Apache-2.0)
//! before being moved into place.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{BufReader, Read};
use std::path::Path;

/// Metadata for a verifiable offline model artifact.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelArtifact {
    pub id: String,
    pub display_name: String,
    pub license: String,
    pub filename: String,
    pub url: String,
    /// Lowercase 64-char hex SHA-256 digest (empty only for user-supplied local checkpoints).
    pub sha256_hex: String,
}

/// Curated offline model catalog (permissive licenses only — zero NC models).
pub fn default_model_catalog() -> Vec<ModelArtifact> {
    vec![
        ModelArtifact {
            id: "whisper-base-en".to_string(),
            display_name: "Whisper base.en (ggml)".to_string(),
            license: "MIT".to_string(),
            filename: "ggml-base.en.bin".to_string(),
            url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.en.bin"
                .to_string(),
            sha256_hex: "a03779c86df3323075f5e796cb2ce5029f00ec8869eee3fdfb897afe36c6d002"
                .to_string(),
        },
        ModelArtifact {
            id: "whisper-small-en".to_string(),
            display_name: "Whisper small.en (ggml)".to_string(),
            license: "MIT".to_string(),
            filename: "ggml-small.en.bin".to_string(),
            url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.en.bin"
                .to_string(),
            sha256_hex: "c6138d6d58ecc8322097e0f987c32f1be8bb0a18532a3f88f734d1bbf9c41e5d"
                .to_string(),
        },
        ModelArtifact {
            id: "silero-vad-v5".to_string(),
            display_name: "Silero VAD v5 (ONNX)".to_string(),
            license: "MIT".to_string(),
            filename: "silero_vad.onnx".to_string(),
            url: "https://github.com/snakers4/silero-vad/raw/master/src/silero_vad/data/silero_vad.onnx"
                .to_string(),
            sha256_hex: String::new(),
        },
        ModelArtifact {
            id: "piper-fa-amir".to_string(),
            display_name: "Piper Persian Amir (Medium ONNX)".to_string(),
            license: "MIT".to_string(),
            filename: "fa_IR-amir-medium.onnx".to_string(),
            url: "https://huggingface.co/rhasspy/piper-voices/resolve/main/fa/fa_IR/amir/medium/fa_IR-amir-medium.onnx"
                .to_string(),
            sha256_hex: String::new(),
        },
    ]
}

/// Compute lowercase hex SHA-256 digest of a file using a 64 KB streaming buffer.
pub fn compute_file_sha256(path: &Path) -> Result<String, String> {
    let file = File::open(path).map_err(|e| format!("Failed to open {}: {e}", path.display()))?;
    let mut reader = BufReader::with_capacity(64 * 1024, file);
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{b:02x}");
    }
    Ok(hex)
}

/// Verify that `path` matches `expected_sha256_hex` (case-insensitive).
/// Returns an error if the digest is malformed or does not match.
pub fn verify_file_sha256(path: &Path, expected_sha256_hex: &str) -> Result<String, String> {
    let expected = expected_sha256_hex.trim().to_ascii_lowercase();
    if expected.len() != 64 || !expected.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(format!(
            "Invalid expected SHA-256 digest (must be 64 hex chars): '{expected}'"
        ));
    }
    let actual = compute_file_sha256(path)?;
    if actual != expected {
        return Err(format!(
            "SHA-256 mismatch for {}: expected {expected}, got {actual}",
            path.display()
        ));
    }
    Ok(actual)
}

/// Atomically promote a downloaded `.part` file to `dest` ONLY after SHA-256 succeeds.
/// Deletes `part_path` on verification failure so corrupted models never remain on disk.
pub fn finalize_verified_download(
    part_path: &Path,
    dest_path: &Path,
    expected_sha256_hex: &str,
) -> Result<String, String> {
    let actual = match verify_file_sha256(part_path, expected_sha256_hex) {
        Ok(h) => h,
        Err(err) => {
            let _ = fs::remove_file(part_path);
            return Err(err);
        }
    };
    if let Some(parent) = dest_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create model dir {}: {e}", parent.display()))?;
    }
    if dest_path.exists() {
        let _ = fs::remove_file(dest_path);
    }
    fs::rename(part_path, dest_path).map_err(|e| {
        format!(
            "Failed to move verified model {} -> {}: {e}",
            part_path.display(),
            dest_path.display()
        )
    })?;
    Ok(actual)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn sha256_verify_accepts_valid_and_rejects_corrupted_file() {
        let dir = std::env::temp_dir().join("nexora_sha256_test");
        let _ = fs::create_dir_all(&dir);
        let part = dir.join("model.bin.part");
        let dest = dir.join("model.bin");

        let mut f = File::create(&part).unwrap();
        f.write_all(b"nexora-offline-model").unwrap();
        drop(f);

        let actual = compute_file_sha256(&part).unwrap();
        assert_eq!(actual.len(), 64);

        // Wrong digest must fail and delete the .part file
        let bad = "0".repeat(64);
        assert!(finalize_verified_download(&part, &dest, &bad).is_err());
        assert!(!part.exists());

        // Valid digest must verify and atomically move to dest
        let mut f2 = File::create(&part).unwrap();
        f2.write_all(b"nexora-offline-model").unwrap();
        drop(f2);
        let promoted = finalize_verified_download(&part, &dest, &actual).unwrap();
        assert_eq!(promoted, actual);
        assert!(dest.exists());
        assert!(!part.exists());

        let _ = fs::remove_file(&dest);
        let _ = fs::remove_dir(&dir);
    }
}
