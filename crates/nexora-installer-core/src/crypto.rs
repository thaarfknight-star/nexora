//! Minisign Ed25519 signature + SHA-256 verification for custom updater downloads.

use crate::payload::sha256_file;
use minisign_verify::{PublicKey, Signature};
use std::path::Path;

/// Decode a Tauri-style base64-encoded minisign public key string.
pub fn decode_pubkey(b64_pubkey: &str) -> Result<PublicKey, String> {
    PublicKey::from_base64(b64_pubkey.trim())
        .or_else(|_| {
            // Support base64-wrapped minisign pubkey file (the format Tauri stores in tauri.conf.json)
            let decoded = base64_decode_simple(b64_pubkey.trim())?;
            let text = String::from_utf8(decoded)
                .map_err(|e| format!("Pubkey UTF-8 decode failed: {e}"))?;
            PublicKey::decode(&text).map_err(|e| format!("Minisign pubkey decode failed: {e}"))
        })
        .map_err(|e| format!("Invalid minisign public key: {e}"))
}

/// Verify BOTH the minisign Ed25519 signature AND the expected SHA-256 hex digest of a downloaded file.
pub fn verify_downloaded_artifact(
    file_path: &Path,
    expected_sha256_hex: &str,
    signature_b64: &str,
    pubkey_b64: &str,
) -> Result<(), String> {
    let expected_sha = expected_sha256_hex.trim().to_ascii_lowercase();
    if expected_sha.len() != 64 {
        return Err("Missing or invalid expected SHA-256 digest in update feed.".to_string());
    }
    let actual_sha = sha256_file(file_path)?;
    if actual_sha != expected_sha {
        return Err(format!(
            "SHA-256 mismatch: expected {expected_sha}, got {actual_sha}"
        ));
    }

    if signature_b64.trim().is_empty() {
        return Err("Unsigned update artifact rejected.".to_string());
    }
    let pk = decode_pubkey(pubkey_b64)?;

    let sig_decoded = base64_decode_simple(signature_b64.trim())?;
    let sig_text =
        String::from_utf8(sig_decoded).map_err(|e| format!("Signature UTF-8 error: {e}"))?;
    let sig = Signature::decode(&sig_text)
        .map_err(|e| format!("Invalid minisign signature format: {e}"))?;

    let bytes = std::fs::read(file_path).map_err(|e| format!("Read artifact failed: {e}"))?;
    pk.verify(&bytes, &sig, false)
        .map_err(|e| format!("Ed25519 signature verification failed: {e}"))
}

fn base64_decode_simple(input: &str) -> Result<Vec<u8>, String> {
    let clean: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if !clean.len().is_multiple_of(4) {
        return Err("Invalid base64 length".to_string());
    }
    let val = |c: u8| -> Result<u8, String> {
        match c {
            b'A'..=b'Z' => Ok(c - b'A'),
            b'a'..=b'z' => Ok(c - b'a' + 26),
            b'0'..=b'9' => Ok(c - b'0' + 52),
            b'+' => Ok(62),
            b'/' => Ok(63),
            _ => Err(format!("Invalid base64 byte: {c}")),
        }
    };
    let mut out = Vec::with_capacity((clean.len() / 4) * 3);
    for chunk in clean.as_chunks::<4>().0 {
        let a = val(chunk[0])?;
        let b = val(chunk[1])?;
        out.push((a << 2) | (b >> 4));
        if chunk[2] != b'=' {
            let c = val(chunk[2])?;
            out.push((b << 4) | (c >> 2));
            if chunk[3] != b'=' {
                let d = val(chunk[3])?;
                out.push((c << 6) | d);
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_nodera_production_pubkey_and_rejects_unsigned() {
        let nodera_pubkey = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDZCMUMyQTUxMDdDMjgwQTQKUldTa2dNSUhVU29jYTV1czZuWjNLakJmbnBtc2F2QjBHRlJyZUlsS0ErM2FnSEdZajNUVWlHVmgK";
        assert!(decode_pubkey(nodera_pubkey).is_ok());

        let tmp = std::env::temp_dir().join("nodera_sig_test.bin");
        std::fs::write(&tmp, b"hello").unwrap();
        let hash = crate::payload::sha256_hex(b"hello");
        // Empty signature must ALWAYS be rejected
        assert!(verify_downloaded_artifact(&tmp, &hash, "", nodera_pubkey).is_err());
        // Wrong SHA-256 must ALWAYS be rejected
        assert!(
            verify_downloaded_artifact(&tmp, &"0".repeat(64), "invalid", nodera_pubkey).is_err()
        );
        let _ = std::fs::remove_file(&tmp);
    }
}
