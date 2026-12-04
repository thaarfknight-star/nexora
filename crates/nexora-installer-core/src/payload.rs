//! Sealed zstd block payload format with per-file SHA-256 and whole-payload SHA-256 seal.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};

pub const PAYLOAD_MAGIC: &[u8; 8] = b"NDRPK001";
pub const DEFAULT_BLOCK_SIZE: usize = 512 * 1024;
pub const SEAL_LEN: usize = 32;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PackedFileEntry {
    pub rel_path: String,
    pub raw_size: u64,
    pub sha256: String,
    pub block_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PayloadManifest {
    pub app_name: String,
    pub version: String,
    pub block_size: usize,
    pub total_uncompressed_bytes: u64,
    pub files: Vec<PackedFileEntry>,
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file =
        fs::File::open(path).map_err(|e| format!("open {} failed: {e}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("read failed: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    Ok(out)
}

/// Build a sealed payload blob from `(rel_path, raw_bytes)` pairs.
pub fn pack_payload(
    app_name: &str,
    version: &str,
    files: &[(&str, &[u8])],
    zstd_level: i32,
) -> Result<Vec<u8>, String> {
    let mut entries = Vec::with_capacity(files.len());
    let mut blocks_buf: Vec<u8> = Vec::new();
    let mut total_raw = 0u64;

    for (rel_path, raw) in files {
        total_raw += raw.len() as u64;
        let file_hash = sha256_hex(raw);
        let mut block_count = 0u32;

        if raw.is_empty() {
            let compressed = zstd::bulk::compress(b"", zstd_level)
                .map_err(|e| format!("zstd compress empty failed: {e}"))?;
            blocks_buf.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
            blocks_buf.extend_from_slice(&compressed);
            block_count = 1;
        } else {
            for chunk in raw.chunks(DEFAULT_BLOCK_SIZE) {
                let compressed = zstd::bulk::compress(chunk, zstd_level)
                    .map_err(|e| format!("zstd compress {rel_path} failed: {e}"))?;
                blocks_buf.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
                blocks_buf.extend_from_slice(&compressed);
                block_count += 1;
            }
        }

        entries.push(PackedFileEntry {
            rel_path: (*rel_path).replace('\\', "/"),
            raw_size: raw.len() as u64,
            sha256: file_hash,
            block_count,
        });
    }

    let manifest = PayloadManifest {
        app_name: app_name.to_string(),
        version: version.to_string(),
        block_size: DEFAULT_BLOCK_SIZE,
        total_uncompressed_bytes: total_raw,
        files: entries,
    };
    let manifest_bytes =
        serde_json::to_vec(&manifest).map_err(|e| format!("serialize manifest failed: {e}"))?;

    let mut out = Vec::with_capacity(8 + 4 + manifest_bytes.len() + blocks_buf.len() + SEAL_LEN);
    out.extend_from_slice(PAYLOAD_MAGIC);
    out.extend_from_slice(&(manifest_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&manifest_bytes);
    out.extend_from_slice(&blocks_buf);

    let seal = Sha256::digest(&out);
    out.extend_from_slice(&seal);
    Ok(out)
}

/// Verify the trailing SHA-256 seal of the entire payload BEFORE writing anything to disk.
pub fn verify_payload_seal(data: &[u8]) -> Result<PayloadManifest, String> {
    if data.len() < 8 + 4 + SEAL_LEN {
        return Err("Payload is truncated or empty.".to_string());
    }
    if &data[..8] != PAYLOAD_MAGIC {
        return Err("Invalid payload magic header.".to_string());
    }

    let body_end = data.len() - SEAL_LEN;
    let expected_seal = &data[body_end..];
    let actual_seal = Sha256::digest(&data[..body_end]);
    if actual_seal.as_slice() != expected_seal {
        return Err(
            "Payload SHA-256 seal mismatch — installer may be corrupted or tampered.".to_string(),
        );
    }

    let manifest_len = u32::from_le_bytes(
        data[8..12]
            .try_into()
            .map_err(|_| "manifest len error".to_string())?,
    ) as usize;
    if 12 + manifest_len > body_end {
        return Err("Payload manifest length out of bounds.".to_string());
    }

    serde_json::from_slice(&data[12..12 + manifest_len])
        .map_err(|e| format!("Invalid payload manifest JSON: {e}"))
}

/// Verify seal, extract all files into `staging_dir`, and verify each file's SHA-256 on disk.
pub fn extract_verified_payload<F>(
    data: &[u8],
    staging_dir: &Path,
    mut on_progress: F,
) -> Result<(PayloadManifest, Vec<PathBuf>), String>
where
    F: FnMut(f32, &str),
{
    let manifest = verify_payload_seal(data)?;
    fs::create_dir_all(staging_dir)
        .map_err(|e| format!("create staging dir {} failed: {e}", staging_dir.display()))?;

    let manifest_len = u32::from_le_bytes(data[8..12].try_into().unwrap()) as usize;
    let body_end = data.len() - SEAL_LEN;
    let mut cursor = Cursor::new(&data[12 + manifest_len..body_end]);
    let mut extracted_paths = Vec::with_capacity(manifest.files.len());
    let total_files = manifest.files.len().max(1);

    for (idx, entry) in manifest.files.iter().enumerate() {
        if entry.rel_path.contains("..") || Path::new(&entry.rel_path).is_absolute() {
            return Err(format!("Unsafe path in payload: {}", entry.rel_path));
        }
        on_progress(idx as f32 / total_files as f32, &entry.rel_path);

        let dest = staging_dir.join(&entry.rel_path);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("create parent dir failed: {e}"))?;
        }
        let mut out_file = fs::File::create(&dest)
            .map_err(|e| format!("create {} failed: {e}", dest.display()))?;

        for _ in 0..entry.block_count {
            let mut len_buf = [0u8; 4];
            cursor
                .read_exact(&mut len_buf)
                .map_err(|e| format!("read block len failed: {e}"))?;
            let blen = u32::from_le_bytes(len_buf) as usize;
            let mut compressed = vec![0u8; blen];
            cursor
                .read_exact(&mut compressed)
                .map_err(|e| format!("read compressed block failed: {e}"))?;
            let raw = zstd::bulk::decompress(&compressed, manifest.block_size + 64 * 1024)
                .map_err(|e| format!("zstd decompress {} failed: {e}", entry.rel_path))?;
            out_file
                .write_all(&raw)
                .map_err(|e| format!("write {} failed: {e}", dest.display()))?;
        }
        out_file.flush().map_err(|e| format!("flush failed: {e}"))?;
        drop(out_file);

        let disk_hash = sha256_file(&dest)?;
        if disk_hash != entry.sha256 {
            return Err(format!(
                "SHA-256 verification failed after extracting {}",
                entry.rel_path
            ));
        }
        extracted_paths.push(dest);
    }

    on_progress(1.0, "verified");
    Ok((manifest, extracted_paths))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_verify_and_extract_roundtrip_and_tamper_rejected() {
        let payload = pack_payload(
            "Nodera",
            "1.6.0",
            &[
                ("nodera.exe", b"MZ_FAKE_BINARY_CONTENT_1234567890"),
                ("LICENSE.txt", b"MIT License - Taha Arefi"),
            ],
            3,
        )
        .expect("pack");

        let manifest = verify_payload_seal(&payload).expect("seal valid");
        assert_eq!(manifest.version, "1.6.0");
        assert_eq!(manifest.files.len(), 2);

        // Tamper 1 byte in the payload -> seal MUST fail before writing anything
        let mut tampered = payload.clone();
        tampered[20] ^= 0xFF;
        assert!(verify_payload_seal(&tampered).is_err());

        let tmp = std::env::temp_dir().join("nodera_payload_test_extract");
        let _ = fs::remove_dir_all(&tmp);
        let (_, paths) = extract_verified_payload(&payload, &tmp, |_, _| {}).expect("extract");
        assert_eq!(paths.len(), 2);
        assert_eq!(
            fs::read(tmp.join("LICENSE.txt")).unwrap(),
            b"MIT License - Taha Arefi"
        );
        let _ = fs::remove_dir_all(&tmp);
    }
}
