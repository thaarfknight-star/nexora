use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-env-changed=NEXORA_PAYLOAD_PATH");
    println!("cargo:rerun-if-changed=payload.bin");

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let dest = out_dir.join("payload.bin");

    let src_candidate = env::var("NEXORA_PAYLOAD_PATH")
        .ok()
        .map(PathBuf::from)
        .filter(|p| p.exists())
        .or_else(|| {
            let local = PathBuf::from("payload.bin");
            local.exists().then_some(local)
        });

    if let Some(src) = src_candidate {
        fs::copy(&src, &dest).expect("copy sealed payload.bin into OUT_DIR");
    } else {
        // Placeholder empty marker so `cargo check` / `cargo clippy` / `cargo test` always succeed before `nodera-pack`.
        fs::write(&dest, b"").expect("write placeholder payload.bin");
    }

    tauri_build::build();
}
