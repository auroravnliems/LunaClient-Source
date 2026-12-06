//! The game as the platform runs it, for an executable to start (docs/layers.md, "How a Horizon
//! crate plugs in"). The official executable (`horizon-official`, Horizon layer) registers its
//! hooks (`horizon_platform::hooks`) and then calls [`main`]; it never names an engine crate.
//!
//! An executable built on it:
//!
//! ```ignore
//! static GAME_IDENTITY: [u8; horizon_game::GAME_IDENTITY.len()] = horizon_game::GAME_IDENTITY;
//!
//! fn main() {
//!     horizon_game::prepare_main_stack();
//!     std::hint::black_box(&GAME_IDENTITY);
//!     my_crate::register();
//!     horizon_game::main();
//! }
//! ```
//!
//! The platform's own parts register here, in [`main`], as they leave the engine (layer plan M6).
#![forbid(unsafe_code)]

/// Identifies an executable as the game for launcher imports, without an API version or build id.
pub const GAME_IDENTITY: [u8; horizon_mod_package::game_identity::MARK.len()] =
    horizon_mod_package::game_identity::MARK;

/// Runs the game with the hooks registered so far, and returns when it ends. Register hooks
/// (`horizon_platform::hooks::register`) before calling it.
pub fn main() {
    horizon_guest_stack::prepare_main();
    horizon_mod_host::exit_if_compile_child();
    let startup = horizon_client::entry::prepare();
    std::hint::black_box(&horizon_mod_package::holder::CAPABILITY);
    // LUNA: các mod Horizon gộp nguyên bản (thay cho danh sách rỗng): chạy như mod native cài qua launcher.
    let (entries, built) = luna_mods();
    horizon_mod_host::main_with(entries, &[], built, startup);
}

/// LUNA: mod cộng đồng dùng API mod của Horizon, liên kết thẳng vào exe (giấy phép + nguồn: crate từng mod,
/// `horizon-client/src/luna/vendor/README.md`). Phần mixin của chúng viết tay trong engine (đánh dấu LUNA).
fn luna_mods() -> (Vec<mod_api::ModEntry>, &'static [mod_api::__private::native::BuiltMod]) {
    use mod_api::__private::native::BuiltMod;
    static BUILT: [BuiltMod; 2] = [
        BuiltMod { id: "universal_viewer", version: "0.2.2", side: mod_api::Side::Client },
        BuiltMod { id: "world_atlas", version: "0.4.1", side: mod_api::Side::Client },
    ];
    // Engine đòi gói của từng mod native cạnh exe (`horizon-native-mods/<id>`); launcher chỉ giải nén exe, nên exe tự
    // ghi gói nhúng sẵn. Ghi không được (thư mục chỉ đọc…) thì chạy không có các mod này thay vì không mở được game.
    if let Err(e) = luna_packages::ensure() {
        eprintln!("LunaClient: không ghi được gói mod gộp sẵn ({e}): chạy không có Universal Viewer / World Atlas");
        return (Vec::new(), &[]);
    }
    let entries = vec![
        mod_api::ModEntry::new("universal_viewer", mod_universal_viewer::hooks()),
        mod_api::ModEntry::new("world_atlas", mod_atlas::hooks()),
    ];
    (entries, &BUILT)
}

/// LUNA: gói (`horizon-mod.toml`, giấy phép, tài nguyên) của các mod gộp sẵn, nhúng trong exe.
mod luna_packages {
    use std::path::Path;

    /// Mã đã biên dịch vào exe; `src/` chỉ để engine nhận đây là gói mod native.
    const STUB_CARGO: &str = "# LUNA: mã mod này đã biên dịch sẵn trong exe Horizon bản Luna (không build lại từ đây).\n\
        [package]\nname = \"luna-bundled-mod\"\nversion = \"0.0.0\"\nedition = \"2024\"\npublish = false\n";
    const STUB_LIB: &str = "//! LUNA: mã mod này đã biên dịch sẵn trong exe Horizon bản Luna; nguồn đầy đủ ở fork\n\
        //! (crates/luna-mod-*) và repo gốc ghi trong horizon-mod.toml / LICENSE.\n";

    const UV: &[(&str, &[u8])] = &[
        ("horizon-mod.toml", include_bytes!("../../luna-mod-universal-viewer/luna-package/horizon-mod.toml")),
        ("LICENSE", include_bytes!("../../luna-mod-universal-viewer/LICENSE")),
        ("icon.png", include_bytes!("../../luna-mod-universal-viewer/icon.png")),
        ("assets/universal_viewer/lang/en_us.json", include_bytes!("../../luna-mod-universal-viewer/assets/universal_viewer/lang/en_us.json")),
        ("assets/universal_viewer/lang/id_id.json", include_bytes!("../../luna-mod-universal-viewer/assets/universal_viewer/lang/id_id.json")),
        ("assets/universal_viewer/lang/vi_vn.json", include_bytes!("../../luna-mod-universal-viewer/assets/universal_viewer/lang/vi_vn.json")),
    ];
    const ATLAS: &[(&str, &[u8])] = &[
        ("horizon-mod.toml", include_bytes!("../../luna-mod-world-atlas/luna-package/horizon-mod.toml")),
        ("LICENSE", include_bytes!("../../luna-mod-world-atlas/LICENSE")),
        ("assets/world_atlas/lang/en_us.json", include_bytes!("../../luna-mod-world-atlas/assets/world_atlas/lang/en_us.json")),
        ("assets/world_atlas/lang/vi_vn.json", include_bytes!("../../luna-mod-world-atlas/assets/world_atlas/lang/vi_vn.json")),
        ("assets/world_atlas/atlases/radar.json", include_bytes!("../../luna-mod-world-atlas/assets/world_atlas/atlases/radar.json")),
    ];

    pub fn ensure() -> std::io::Result<()> {
        let exe = std::env::current_exe()?;
        let root = exe.with_file_name(horizon_mod_package::mod_list::NATIVE_DIR);
        for (id, files) in [("universal_viewer", UV), ("world_atlas", ATLAS)] {
            let dir = root.join(id);
            write(&dir, "Cargo.toml", STUB_CARGO.as_bytes())?;
            write(&dir, "src/lib.rs", STUB_LIB.as_bytes())?;
            for (path, bytes) in files {
                write(&dir, path, bytes)?;
            }
        }
        Ok(())
    }

    /// Ghi khi tệp chưa có hoặc khác (mỗi lần mở game chỉ đọc so sánh vài KB).
    fn write(dir: &Path, rel: &str, bytes: &[u8]) -> std::io::Result<()> {
        let path = dir.join(rel);
        if std::fs::read(&path).is_ok_and(|old| old == bytes) {
            return Ok(());
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, bytes)
    }
}

/// Establish the executable main thread stack before initialization.
pub use horizon_guest_stack::prepare_main as prepare_main_stack;
