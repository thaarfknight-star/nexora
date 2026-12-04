//! CLI tool to pack app binaries & licenses into a sealed zstd payload.bin for `nodera-setup`.

use nexora_installer_core::payload::{pack_payload, sha256_hex};
use std::fs;
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 5 {
        eprintln!(
            "Usage: nexora-pack <app_name> <version> <output_payload.bin> <rel_path=src_path>..."
        );
        std::process::exit(2);
    }

    let app_name = &args[1];
    let version = &args[2];
    let out_path = PathBuf::from(&args[3]);

    let mut owned: Vec<(String, Vec<u8>)> = Vec::new();
    for pair in &args[4..] {
        let Some((rel, src)) = pair.split_once('=') else {
            eprintln!("Invalid file spec (expected rel=src): {pair}");
            std::process::exit(2);
        };
        let bytes = fs::read(src).unwrap_or_else(|e| {
            eprintln!("Failed to read {src}: {e}");
            std::process::exit(1);
        });
        owned.push((rel.to_string(), bytes));
    }

    let refs: Vec<(&str, &[u8])> = owned
        .iter()
        .map(|(r, b)| (r.as_str(), b.as_slice()))
        .collect();
    let sealed = pack_payload(app_name, version, &refs, 15).unwrap_or_else(|e| {
        eprintln!("Pack failed: {e}");
        std::process::exit(1);
    });

    if let Some(parent) = out_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    fs::write(&out_path, &sealed).unwrap_or_else(|e| {
        eprintln!("Write {} failed: {e}", out_path.display());
        std::process::exit(1);
    });
    println!(
        "Packed {} v{} -> {} ({} bytes, sha256={})",
        app_name,
        version,
        out_path.display(),
        sealed.len(),
        sha256_hex(&sealed)
    );
}
