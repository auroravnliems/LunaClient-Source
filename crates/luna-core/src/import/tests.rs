//! Test nhập từ launcher khác, dùng thư mục giả lập trong thư mục tạm (không đụng dữ liệu thật).

use std::{
    io::{Cursor, Write},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, Ordering},
    },
};

use super::*;

static COUNTER: AtomicU32 = AtomicU32::new(0);

struct Sandbox {
    root: PathBuf,
}

impl Sandbox {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "luna-import-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("home")).unwrap();
        std::fs::create_dir_all(root.join("roaming")).unwrap();
        std::fs::create_dir_all(root.join("local")).unwrap();
        Self { root }
    }

    fn home(&self) -> PathBuf {
        self.root.join("home")
    }

    fn roaming(&self) -> PathBuf {
        self.root.join("roaming")
    }

    fn env(&self) -> Env {
        Env {
            home: self.home(),
            roaming: self.roaming(),
            local: self.root.join("local"),
            own_roots: vec![self.roaming().join("LunaClient")],
        }
    }

    fn paths(&self) -> Paths {
        Paths::new(self.roaming().join("LunaClient"))
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn jar(entries: &[(&str, &str)]) -> Vec<u8> {
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in entries {
        w.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(data.as_bytes()).unwrap();
    }
    w.finish().unwrap().into_inner()
}

fn fabric_jar(id: &str, mc: &str) -> Vec<u8> {
    jar(&[("fabric.mod.json", &format!(r#"{{"id":"{id}","depends":{{"minecraft":"{mc}"}}}}"#))])
}

fn forge_jar(id: &str, range: &str) -> Vec<u8> {
    jar(&[(
        "META-INF/mods.toml",
        &format!("[[mods]]\nmodId=\"{id}\"\n[[dependencies.{id}]]\nmodId=\"minecraft\"\nversionRange=\"{range}\"\n"),
    )])
}

fn write(path: impl AsRef<Path>, data: impl AsRef<[u8]>) {
    let path = path.as_ref();
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, data).unwrap();
}

fn all_instances(sources: &[DetectedSource]) -> Vec<&DetectedInstance> {
    sources.iter().flat_map(|s| s.instances.iter()).collect()
}

fn find<'a>(sources: &'a [DetectedSource], source: &str) -> &'a DetectedSource {
    sources.iter().find(|s| s.id == source).unwrap_or_else(|| panic!("không có nguồn {source}"))
}

#[tokio::test]
async fn detects_prism_from_mmc_pack() {
    let sb = Sandbox::new();
    let inst = sb.roaming().join("PrismLauncher/instances/Sinh Ton");
    write(inst.join("instance.cfg"), "[General]\nname=Sinh Tồn 1.21\nInstanceType=OneSix\n");
    write(
        inst.join("mmc-pack.json"),
        r#"{"components":[{"uid":"net.minecraft","version":"1.21.4"},{"uid":"net.fabricmc.fabric-loader","version":"0.16.10"}],"formatVersion":1}"#,
    );
    write(inst.join(".minecraft/mods/sodium.jar"), fabric_jar("sodium", "~1.21.4"));
    write(inst.join(".minecraft/mods/old.jar.disabled"), fabric_jar("old", "~1.21.4"));
    write(inst.join(".minecraft/options.txt"), "lang:vi_vn\n");
    write(inst.join(".minecraft/config/sodium.json"), "{}");
    write(inst.join(".minecraft/resourcepacks/rp.zip"), "x");
    // Thư mục không phải instance (không có instance.cfg / mmc-pack.json) bị bỏ qua.
    write(sb.roaming().join("PrismLauncher/instances/_LAUNCHER_TEMP/x.txt"), "x");

    let found = detect(sb.env()).await.unwrap();
    let prism = find(&found, "prism");
    assert_eq!(prism.name, "Prism Launcher");
    assert_eq!(prism.instances.len(), 1);
    let i = &prism.instances[0];
    assert_eq!(i.name, "Sinh Tồn 1.21");
    assert_eq!(i.game_version.as_deref(), Some("1.21.4"));
    assert_eq!(i.version_origin, VersionOrigin::Metadata);
    assert_eq!(i.loader, Loader::Fabric);
    assert_eq!((i.mod_count, i.disabled_mod_count), (1, 1));
    assert!(i.settings.options && i.settings.config && i.settings.resource_packs == 1);
    assert!(i.blocked.is_none());
}

#[tokio::test]
async fn detects_curseforge_instance() {
    let sb = Sandbox::new();
    let dir = sb.home().join("curseforge/minecraft/Instances/Cool Pack");
    write(
        dir.join("minecraftinstance.json"),
        r#"{"name":"Cool Pack","gameVersion":"1.20.1","baseModLoader":{"name":"forge-47.2.0","minecraftVersion":"1.20.1"}}"#,
    );
    write(dir.join("mods/jei.jar"), forge_jar("jei", "[1.20.1]"));
    write(dir.join("options.txt"), "x");

    let found = detect(sb.env()).await.unwrap();
    let i = &find(&found, "curseforge").instances[0];
    assert_eq!(i.name, "Cool Pack");
    assert_eq!((i.game_version.as_deref(), i.loader), (Some("1.20.1"), Loader::Forge));
    assert_eq!(i.mod_count, 1);
}

#[tokio::test]
async fn detects_minecraft_profiles_with_game_dir() {
    let sb = Sandbox::new();
    let mc = sb.roaming().join(".minecraft");
    let custom = sb.root.join("custom-game");
    write(
        mc.join("launcher_profiles.json"),
        format!(
            r#"{{"profiles":{{
              "a":{{"name":"","type":"latest-release","lastVersionId":"latest-release","lastUsed":"1970-01-01T00:00:00.000Z"}},
              "b":{{"name":"Kỹ thuật","gameDir":{dir},"lastVersionId":"fabric-loader-0.16.10-1.21.4","lastUsed":"2026-10-01T00:00:00.000Z"}}
            }},"authenticationDatabase":{{"secret":"khong-duoc-doc"}}}}"#,
            dir = serde_json::to_string(&custom.to_string_lossy()).unwrap()
        ),
    );
    write(mc.join("options.txt"), "x");
    write(mc.join("launcher_accounts.json"), "TOKEN");
    write(custom.join("mods/a.jar"), fabric_jar("a", "~1.21.4"));
    write(custom.join("options.txt"), "y");

    let found = detect(sb.env()).await.unwrap();
    let src = find(&found, "minecraft");
    assert_eq!(src.name, "Minecraft (.minecraft)");
    assert_eq!(src.instances.len(), 2);
    let tech = src.instances.iter().find(|i| i.name == "Kỹ thuật").unwrap();
    assert_eq!((tech.game_version.as_deref(), tech.loader, tech.mod_count), (Some("1.21.4"), Loader::Fabric, 1));
    let root = src.instances.iter().find(|i| i.name == "Minecraft").unwrap();
    assert_eq!((root.loader, root.mod_count, root.game_version.clone()), (Loader::Vanilla, 0, None));
    assert_eq!(root.version_origin, VersionOrigin::Unknown);
}

#[tokio::test]
async fn tlauncher_marker_names_source_and_version_json_is_used() {
    let sb = Sandbox::new();
    let mc = sb.roaming().join(".minecraft");
    write(
        mc.join("TlauncherProfiles.json"),
        r#"{"profiles":{"x":{"name":"Fabric 1.21.4","lastVersionId":"Fabric 1.21.4","lastUsed":"2026-10-01"}}}"#,
    );
    write(
        mc.join("versions/Fabric 1.21.4/Fabric 1.21.4.json"),
        r#"{"id":"Fabric 1.21.4","inheritsFrom":"1.21.4","libraries":[{"name":"net.fabricmc:fabric-loader:0.16.10"}]}"#,
    );
    write(mc.join("mods/a.jar"), fabric_jar("a", "*"));
    let found = detect(sb.env()).await.unwrap();
    let src = find(&found, "minecraft");
    assert_eq!(src.name, "TLauncher (.minecraft)");
    assert_eq!((src.instances[0].game_version.as_deref(), src.instances[0].loader), (Some("1.21.4"), Loader::Fabric));
}

#[tokio::test]
async fn detects_lunar_mod_folders_with_options_from_dot_minecraft() {
    let sb = Sandbox::new();
    write(sb.home().join(".lunarclient/profiles/1.21/mods/fabric-1.21.11/a.jar"), fabric_jar("a", "~1.21.11"));
    write(sb.home().join(".lunarclient/profiles/1.21/mods/fabric-1.21.11/b.jar"), fabric_jar("b", "~1.21.11"));
    write(sb.home().join(".lunarclient/profiles/lunar/1.21/mods/fabric-1.21.4/c.jar"), fabric_jar("c", "~1.21.4"));
    write(sb.home().join(".lunarclient/profiles/1.21/logs/x.log"), "x");
    write(sb.roaming().join(".minecraft/options.txt"), "lang:vi_vn");
    write(sb.roaming().join(".minecraft/saves/Thế giới/level.dat"), "x");

    let found = detect(sb.env()).await.unwrap();
    let lunar = find(&found, "lunar");
    assert_eq!(lunar.instances.len(), 2);
    let a = lunar.instances.iter().find(|i| i.game_version.as_deref() == Some("1.21.11")).unwrap();
    assert_eq!((a.loader, a.mod_count), (Loader::Fabric, 2));
    assert!(a.settings.options);
    // Thế giới thuộc về mục `.minecraft`, không nhân đôi theo từng phiên bản Lunar.
    assert_eq!(a.save_count, 0);
}

#[tokio::test]
async fn detects_atlauncher_and_modrinth_infers_from_mods() {
    let sb = Sandbox::new();
    let at = sb.roaming().join("ATLauncher/instances/262");
    write(
        at.join("instance.json"),
        r#"{"id":"26.2","launcher":{"name":"Fabulous 26.2","loaderVersion":{"type":"Fabric","version":"0.19.5"}}}"#,
    );
    write(at.join("mods/a.jar"), fabric_jar("a", "*"));

    let mr = sb.roaming().join("ModrinthApp/profiles/Pack Mình");
    for (i, id) in ["a", "b", "c"].iter().enumerate() {
        write(mr.join(format!("mods/{i}.jar")), fabric_jar(id, "~1.21.4"));
    }
    write(mr.join("mods/lib.jar"), jar(&[("x.txt", "thư viện không khai báo")]));

    let found = detect(sb.env()).await.unwrap();
    let a = &find(&found, "atlauncher").instances[0];
    assert_eq!((a.name.as_str(), a.game_version.as_deref(), a.loader), ("Fabulous 26.2", Some("26.2"), Loader::Fabric));
    let m = &find(&found, "modrinth").instances[0];
    assert_eq!(
        (m.game_version.as_deref(), m.loader, m.version_origin),
        (Some("1.21.4"), Loader::Fabric, VersionOrigin::Mods)
    );
    assert_eq!(m.mod_count, 4);
}

#[tokio::test]
async fn unknown_loader_is_blocked_and_unknown_version_is_reported() {
    let sb = Sandbox::new();
    let mr = sb.roaming().join("ModrinthApp/profiles/Lạ");
    write(mr.join("mods/lib.jar"), jar(&[("x.txt", "không khai báo")]));
    let found = detect(sb.env()).await.unwrap();
    let i = &find(&found, "modrinth").instances[0];
    assert!(i.blocked.is_some());

    // Có loader nhưng mod không nói gì về phiên bản Minecraft → chưa rõ để người chơi chọn.
    let sb = Sandbox::new();
    write(sb.roaming().join("ModrinthApp/profiles/P/mods/a.jar"), jar(&[("fabric.mod.json", r#"{"id":"a"}"#)]));
    let found = detect(sb.env()).await.unwrap();
    let i = &find(&found, "modrinth").instances[0];
    assert_eq!((i.loader, i.game_version.clone(), i.version_origin), (Loader::Fabric, None, VersionOrigin::Unknown));
}

#[tokio::test]
async fn own_launcher_folders_are_ignored() {
    let sb = Sandbox::new();
    let own = sb.paths();
    write(own.game_dir("x-1").join("mods/a.jar"), fabric_jar("a", "*"));
    // Hồ sơ của launcher khác trỏ gameDir vào thư mục dữ liệu của chính launcher này.
    let mc = sb.roaming().join(".minecraft");
    write(
        mc.join("launcher_profiles.json"),
        format!(
            r#"{{"profiles":{{"p":{{"name":"Của Luna","gameDir":{},"lastVersionId":"1.21.4"}}}}}}"#,
            serde_json::to_string(&own.game_dir("x-1").to_string_lossy()).unwrap()
        ),
    );
    write(mc.join("options.txt"), "x");
    let found = detect(sb.env()).await.unwrap();
    assert!(all_instances(&found).iter().all(|i| i.name != "Của Luna"));
}

#[tokio::test]
async fn import_copies_mods_and_settings_but_never_accounts() {
    let sb = Sandbox::new();
    let mc = sb.roaming().join(".minecraft");
    write(
        mc.join("launcher_profiles.json"),
        r#"{"profiles":{"p":{"name":"","lastVersionId":"fabric-loader-0.16.10-1.21.4","lastUsed":"2026-01-01"}}}"#,
    );
    write(mc.join("mods/sodium.jar"), fabric_jar("sodium", "~1.21.4"));
    write(mc.join("mods/off.jar.disabled"), fabric_jar("off", "~1.21.4"));
    write(mc.join("mods/meteor.jar"), fabric_jar("meteor-client", "~1.21.4"));
    write(mc.join("mods/forge-only.jar"), forge_jar("fo", "[1.21.4]"));
    write(mc.join("mods/lunaclient-mod.jar"), fabric_jar("lunaclient", "*"));
    write(mc.join("options.txt"), "lang:vi_vn\nfov:90\n");
    write(mc.join("optionsof.txt"), "ofFastRender:true");
    write(mc.join("servers.dat"), "NBT");
    write(mc.join("config/sodium.json"), "{}");
    write(mc.join("config/sub/deep.toml"), "a=1");
    write(mc.join("config/accounts.json"), "TOKEN-TRONG-CONFIG");
    write(mc.join("config/lunaclient.json"), "{}");
    write(mc.join("resourcepacks/rp.zip"), "zip");
    write(mc.join("shaderpacks/sh.zip"), "zip");
    write(mc.join("saves/Thế giới 1/level.dat"), "lvl");
    write(mc.join("saves/Thế giới 1/region/r.0.0.mca"), "mca");
    write(mc.join("saves/Thế giới 1/session.lock"), "lock");
    // File tài khoản của launcher nguồn — tuyệt đối không được sang.
    write(mc.join("launcher_accounts.json"), "TOKEN");
    write(mc.join("launcher_accounts_microsoft_store.json"), "TOKEN");
    write(mc.join("usercache.json"), "[]");
    write(mc.join("TlauncherProfiles.json"), r#"{"profiles":{}}"#);

    let sources = detect(sb.env()).await.unwrap();
    let id = find(&sources, "minecraft").instances[0].id.clone();
    assert!(find(&sources, "minecraft").instances[0].save_count == 1);

    let events = Arc::new(Mutex::new(Vec::<ImportProgress>::new()));
    let sink = events.clone();
    let progress: ProgressFn = Arc::new(move |p| sink.lock().unwrap().push(p));
    let req =
        ImportRequest { items: vec![ImportItem { id: id.clone(), name: None, game_version: None }], copy_saves: false };
    let report = run(&sb.paths(), &sb.env(), req, progress.clone()).await.unwrap();

    let r = &report.instances[0];
    assert!(r.error.is_none(), "{:?}", r.error);
    let inst = r.instance.as_ref().unwrap();
    assert_eq!((inst.game_version.as_str(), inst.loader), ("1.21.4", Loader::Fabric));
    let game = sb.paths().game_dir(&inst.id);
    assert!(game.join("mods/sodium.jar").is_file() && game.join("mods/off.jar.disabled").is_file());
    assert!(!game.join("mods/meteor.jar").exists(), "mod gian lận phải bị bỏ");
    assert!(!game.join("mods/forge-only.jar").exists(), "mod sai loader phải bị bỏ");
    assert!(!game.join("mods/lunaclient-mod.jar").exists());
    assert_eq!(r.mods_copied, 2);
    for f in [
        "options.txt",
        "optionsof.txt",
        "servers.dat",
        "config/sodium.json",
        "config/sub/deep.toml",
        "resourcepacks/rp.zip",
        "shaderpacks/sh.zip",
    ] {
        assert!(game.join(f).is_file(), "thiếu {f}");
    }
    assert_eq!(std::fs::read_to_string(game.join("options.txt")).unwrap(), "lang:vi_vn\nfov:90\n");
    assert_eq!(r.settings_copied, 7);
    // Mặc định không chép thế giới.
    assert!(!game.join("saves/Thế giới 1").exists());
    assert_eq!(r.worlds_copied, 0);
    let reasons: Vec<String> = r.skipped.iter().map(|s| format!("{}: {}", s.file, s.reason)).collect();
    assert!(reasons.iter().any(|s| s.starts_with("meteor.jar") && s.contains("gian lận")), "{reasons:?}");
    assert!(reasons.iter().any(|s| s.starts_with("forge-only.jar") && s.contains("Forge")), "{reasons:?}");

    // Không có file tài khoản / token nào trong instance mới (kể cả trong config/).
    let mut stack = vec![sb.paths().instance_dir(&inst.id)];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            if e.path().is_dir() {
                stack.push(e.path());
            } else {
                let n = e.file_name().to_string_lossy().to_ascii_lowercase();
                assert!(!copy::is_sensitive(&n) && !n.starts_with("lunaclient.json"), "đã chép file nhạy cảm: {n}");
                if n.ends_with(".json") || n.ends_with(".dat") || n.ends_with(".txt") {
                    assert!(!std::fs::read_to_string(e.path()).unwrap_or_default().contains("TOKEN"));
                }
            }
        }
    }
    // Có báo tiến độ.
    assert!(
        events.lock().unwrap().iter().any(|e| e.stage == "mods") && events.lock().unwrap().iter().all(|e| e.total == 1)
    );
    // Instance mới hiện trong danh sách của launcher.
    assert_eq!(instances::list(&sb.paths()).await.len(), 1);

    // Nhập lần hai, bật chép thế giới: tên trùng được thêm hậu tố, thế giới sang đủ file (trừ session.lock).
    let req = ImportRequest { items: vec![ImportItem { id, name: None, game_version: None }], copy_saves: true };
    let report = run(&sb.paths(), &sb.env(), req, progress).await.unwrap();
    let r2 = &report.instances[0];
    assert_eq!(r2.name, "Minecraft (2)");
    assert_eq!(r2.worlds_copied, 1);
    let g2 = sb.paths().game_dir(&r2.instance.as_ref().unwrap().id);
    assert!(g2.join("saves/Thế giới 1/level.dat").is_file() && g2.join("saves/Thế giới 1/region/r.0.0.mca").is_file());
    assert!(!g2.join("saves/Thế giới 1/session.lock").exists());
    // Launcher nguồn không bị đổi gì.
    assert_eq!(std::fs::read_to_string(mc.join("launcher_accounts.json")).unwrap(), "TOKEN");
    assert!(mc.join("mods/meteor.jar").is_file());
}

#[tokio::test]
async fn import_requires_version_when_unknown_and_accepts_override() {
    let sb = Sandbox::new();
    write(sb.roaming().join("ModrinthApp/profiles/P/mods/a.jar"), jar(&[("fabric.mod.json", r#"{"id":"a"}"#)]));
    write(sb.roaming().join("ModrinthApp/profiles/P/options.txt"), "x");
    let sources = detect(sb.env()).await.unwrap();
    let id = find(&sources, "modrinth").instances[0].id.clone();

    let req =
        ImportRequest { items: vec![ImportItem { id: id.clone(), name: None, game_version: None }], copy_saves: false };
    let report = run(&sb.paths(), &sb.env(), req, no_progress()).await.unwrap();
    assert!(report.instances[0].error.as_deref().unwrap().contains("Chưa chọn bản Minecraft"));
    assert!(instances::list(&sb.paths()).await.is_empty());

    let item = ImportItem { id, name: Some("Của tôi".into()), game_version: Some("1.21.1".into()) };
    let report = run(&sb.paths(), &sb.env(), ImportRequest { items: vec![item], copy_saves: false }, no_progress())
        .await
        .unwrap();
    let r = &report.instances[0];
    assert!(r.error.is_none(), "{:?}", r.error);
    let inst = r.instance.as_ref().unwrap();
    assert_eq!((inst.name.as_str(), inst.game_version.as_str(), r.mods_copied), ("Của tôi", "1.21.1", 1));

    // Id lạ → báo lỗi, không tạo gì.
    let req = ImportRequest {
        items: vec![ImportItem { id: "x:123".into(), name: None, game_version: None }],
        copy_saves: false,
    };
    let report = run(&sb.paths(), &sb.env(), req, no_progress()).await.unwrap();
    assert!(report.instances[0].error.is_some());
}

/// Chạy dò thật trên máy này (chỉ đọc), in tên nguồn + số mod. Chạy: `cargo test -p luna-core import_real -- --ignored --nocapture`.
#[tokio::test]
#[ignore]
async fn import_real_machine_detect() {
    let sources = detect(Env::system()).await.unwrap();
    for s in &sources {
        println!("== {} ({} instance)", s.name, s.instances.len());
        for i in &s.instances {
            println!(
                "   - {} | MC {} ({:?}) | {} | mod {}+{} tắt | options={} servers={} config={} rp={} sh={} | saves {} | {} MB{}{}",
                i.name,
                i.game_version.as_deref().unwrap_or("?"),
                i.version_origin,
                i.loader.label(),
                i.mod_count,
                i.disabled_mod_count,
                i.settings.options,
                i.settings.servers,
                i.settings.config,
                i.settings.resource_packs,
                i.settings.shader_packs,
                i.save_count,
                i.size / 1024 / 1024,
                i.blocked.as_deref().map(|b| format!(" | KHOÁ: {b}")).unwrap_or_default(),
                i.note.as_deref().map(|n| format!(" | {n}")).unwrap_or_default(),
            );
        }
    }
}

/// Nhập thật dữ liệu của máy này vào thư mục TẠM (không đụng launcher nguồn, không đụng dữ liệu LunaClient thật).
/// Chạy: `cargo test -p luna-core import_real_run -- --ignored --nocapture`.
#[tokio::test]
#[ignore]
async fn import_real_run() {
    let tmp = std::env::temp_dir().join(format!("luna-import-real-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let paths = Paths::new(&tmp);
    paths.ensure_dirs().await.unwrap();
    let env = Env::system();
    let sources = detect(env.clone()).await.unwrap();
    let items: Vec<ImportItem> = all_instances(&sources)
        .into_iter()
        .filter(|i| i.mod_count > 0 && i.blocked.is_none())
        .map(|i| ImportItem { id: i.id.clone(), name: None, game_version: None })
        .collect();
    let report = run(&paths, &env, ImportRequest { items, copy_saves: false }, no_progress()).await.unwrap();
    for r in &report.instances {
        println!(
            "{} ({}) -> mod {}, cài đặt {}, bỏ qua {}{}{}",
            r.name,
            r.source,
            r.mods_copied,
            r.settings_copied,
            r.skipped.len() as u32 + r.skipped_more,
            r.error.as_deref().map(|e| format!(" LỖI: {e}")).unwrap_or_default(),
            r.skipped.iter().take(5).map(|s| format!("\n    bỏ qua {}: {}", s.file, s.reason)).collect::<String>(),
        );
    }
    let _ = std::fs::remove_dir_all(&tmp);
}
