//! Ký manifest `luna-horizon.json` (exe Horizon bản Luna) bằng khoá Ed25519 của LunaClient.
//!
//! Khoá bí mật = 32 byte ngẫu nhiên dạng base64 trong một tệp NGOÀI repo
//! (mặc định `%LOCALAPPDATA%\LunaClientBuild\keys\horizon-luna.key`, xem HANDOFF). Khoá công khai ghim cứng ở
//! `crates/luna-core/src/horizon/luna.rs` (`LUNA_KEYS`).
//!
//! ```text
//! cargo run -p luna-core --example horizon_luna_sign -- pubkey <tệp-khoá>
//! cargo run -p luna-core --example horizon_luna_sign -- sign <tệp-khoá> <luna-horizon.json>   → ghi <…>.sig
//! ```

use base64::{Engine, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signer, SigningKey};

fn key(path: &str) -> SigningKey {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("không đọc được khoá {path}: {e}"));
    let raw = STANDARD.decode(text.trim()).expect("khoá không phải base64");
    let seed: [u8; 32] = raw.try_into().expect("khoá phải đủ 32 byte");
    SigningKey::from_bytes(&seed)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["pubkey", k] => println!("{}", STANDARD.encode(key(k).verifying_key().to_bytes())),
        ["sign", k, manifest] => {
            let body = std::fs::read(manifest).unwrap_or_else(|e| panic!("không đọc được {manifest}: {e}"));
            let sig = key(k).sign(&luna_core::horizon::luna::signed_message(&body));
            let out = format!("{manifest}.sig");
            std::fs::write(&out, format!("{}\n", STANDARD.encode(sig.to_bytes()))).expect("không ghi được chữ ký");
            println!("đã ký → {out}");
        }
        _ => {
            eprintln!("dùng: horizon_luna_sign pubkey <khoá> | sign <khoá> <luna-horizon.json>");
            std::process::exit(2);
        }
    }
}
