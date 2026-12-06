//! Chống mod / client gian lận. Chạy ngầm trước MỖI lần chơi, không có tuỳ chọn tắt
//! (khác với quét mã độc trong `scanner`, người chơi tắt được trong Cài đặt).
//!
//! Mod bị phát hiện được chuyển vào `quarantine/cheats/` (không còn trong thư mục mods, không bật lại được từ launcher).
//! **Freecam được phép** theo yêu cầu chủ server.
//!
//! Cách nhận diện (tĩnh, không chạy code):
//! 1. Id mod (fabric.mod.json / quilt.mod.json / mods.toml) nằm trong danh sách client hack đã biết,
//!    hoặc chứa từ khoá chỉ dùng cho tính năng gian lận (killaura, triggerbot, xray…).
//! 2. Addon phụ thuộc một client hack (ví dụ addon của Meteor khai báo `depends: meteor-client`).
//! 3. Gói Java của client hack đã biết (net/ccbluex/liquidbounce/, meteordevelopment/meteorclient/…).
//! 4. Từ 3 module gian lận khác nhau trở lên theo tên class (KillAura, Scaffold, AutoCrystal…) — bắt client tự build / đổi tên.
//!
//! Chỉ là lớp chặn phía máy khách: người cố tình vẫn có thể lách bằng launcher khác. Server nên chạy thêm anticheat
//! phía server (Grim, Vulcan…).

use std::{
    collections::BTreeSet,
    io::{Cursor, Read, Seek},
    path::{Path, PathBuf},
};

use serde::Serialize;

use crate::{Core, Error, Result};

/// Id mod của client hack / mod gian lận đã biết (so khớp chính xác, chữ thường).
const CHEAT_IDS: &[&str] = &[
    "liquidbounce",
    "meteor-client",
    "wurst",
    "aristois",
    "bleachhack",
    "thunderhack",
    "coffeeclient",
    "boze",
    "kamiblue",
    "salhack",
    "konas",
    "phobos",
    "rusherhack",
    "baritone",
    "baritone-meteor",
    "aoba",
    "nightware",
    "doomsday",
    "gamesense",
    "advanced-xray",
    "advancedxray",
    "advanced_xray",
    "xray",
    "xray-fabric",
    "autototem",
    "auto-totem",
    "auto_totem",
    "triggerbot",
    "autoclicker",
    "auto-clicker",
    "killaura",
    "maceattackassistance",
    "mace-attack-assistance",
    "mace_attack_assistance",
];

/// Từ khoá trong id mod chỉ xuất hiện ở tính năng gian lận.
const CHEAT_ID_WORDS: &[&str] = &[
    "killaura",
    "triggerbot",
    "aimbot",
    "autoclick",
    "autototem",
    "xray",
    "crystalaura",
    "autocrystal",
    "anchoraura",
    "maceattack",
    "attackassist",
    "hitboxexpand",
    "reachhack",
];

/// Id không bao giờ bị coi là gian lận theo id (Freecam theo yêu cầu). Mã client hack bên trong vẫn bị bắt.
const ALLOWED_IDS: &[&str] = &["freecam", "freecam-fabric", "freecam_fabric"];

/// Gói Java của client hack đã biết (đường dẫn trong jar).
const CHEAT_PACKAGES: &[&str] = &[
    "net/ccbluex/liquidbounce/",
    "meteordevelopment/meteorclient/",
    "net/wurstclient/",
    "me/aristois/",
    "org/bleachhack/",
    "thunder/hack/",
    "dev/boze/",
    "com/lambda/client/",
    "me/zeroeightsix/kami/",
    "me/ionar/salhack/",
    "me/rigamortis/seppuku/",
    "baritone/api/",
    "net/aoba/",
    "dev/lvstrng/argon/",
    "me/alpha432/oyvey/",
    "com/futureclient/",
    "dev/blackout/",
];

/// Tên module gian lận (đã bỏ tiền tố/hậu tố `Module`, `Hack`, `Feature`…, viết thường).
const CHEAT_MODULES: &[&str] = &[
    "killaura",
    "crystalaura",
    "autocrystal",
    "anchoraura",
    "bedaura",
    "triggerbot",
    "autoclicker",
    "aimbot",
    "scaffold",
    "scaffoldwalk",
    "antiknockback",
    "nofall",
    "autototem",
    "nuker",
    "xray",
    "tracers",
    "elytrafly",
    "boatfly",
    "autoanchor",
    "criticals",
    "speedmine",
    "noslow",
    "surround",
    "holefiller",
    "autotrap",
];

/// Số module gian lận khác nhau tối thiểu để kết luận là client hack.
const MODULE_THRESHOLD: usize = 3;
const MAX_NESTED: usize = 64;
const MAX_NESTED_SIZE: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheatHit {
    pub file: String,
    pub reason: String,
}

fn is_allowed(id: &str) -> bool {
    ALLOWED_IDS.contains(&id) || id.starts_with("freecam")
}

fn cheat_id(id: &str) -> Option<String> {
    let id = id.trim().to_ascii_lowercase();
    if id.is_empty() || is_allowed(&id) {
        return None;
    }
    if CHEAT_IDS.contains(&id.as_str()) {
        return Some(format!("mod gian lận \"{id}\""));
    }
    let squashed: String = id.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    CHEAT_ID_WORDS.iter().find(|w| squashed.contains(*w)).map(|w| format!("mod \"{id}\" có tính năng gian lận ({w})"))
}

/// Đọc id mod + id phụ thuộc từ file mô tả mod (Fabric/Quilt JSON, Forge/NeoForge TOML).
pub(crate) fn ids_from_manifest(name: &str, text: &str) -> (Vec<String>, Vec<String>) {
    let mut ids = Vec::new();
    let mut deps = Vec::new();
    if name.ends_with(".json") {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else { return (ids, deps) };
        let root = v.get("quilt_loader").unwrap_or(&v);
        if let Some(id) = root.get("id").and_then(|x| x.as_str()) {
            ids.push(id.to_owned());
        }
        for key in ["depends", "recommends"] {
            match root.get(key) {
                Some(serde_json::Value::Object(m)) => deps.extend(m.keys().cloned()),
                Some(serde_json::Value::Array(a)) => deps.extend(a.iter().filter_map(|d| {
                    d.as_str().map(str::to_owned).or_else(|| d.get("id").and_then(|x| x.as_str()).map(str::to_owned))
                })),
                _ => {}
            }
        }
    } else {
        // TOML: chỉ cần `modId="..."` — không kéo thêm thư viện TOML.
        for line in text.lines() {
            let l = line.trim();
            if let Some(rest) = l.strip_prefix("modId") {
                let val = rest.trim_start().trim_start_matches('=').trim().trim_matches('"').trim_matches('\'');
                // modId trong [[dependencies.x]] là phụ thuộc, mục [[mods]] là chính mod.
                ids.push(val.to_owned());
            }
        }
        if let Some(first) = ids.first().cloned() {
            deps = ids.split_off(1);
            ids = vec![first];
        }
    }
    (ids, deps)
}

fn normalize_class(entry: &str) -> Option<String> {
    let stem = entry.rsplit('/').next()?.strip_suffix(".class")?;
    let stem = stem.split('$').next()?.to_ascii_lowercase();
    let mut s = stem.as_str();
    for p in ["module", "hack", "feature", "cheat"] {
        s = s.strip_prefix(p).unwrap_or(s);
    }
    for suf in ["module", "hack", "feature", "cheat", "mod"] {
        s = s.strip_suffix(suf).unwrap_or(s);
    }
    Some(s.to_owned())
}

fn inspect_zip<R: Read + Seek>(reader: R, depth: u8, modules: &mut BTreeSet<String>) -> Result<Option<String>> {
    let mut zip = zip::ZipArchive::new(reader)?;
    let mut nested = Vec::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i)?;
        let Ok(name) = f.name().map(|n| n.into_owned()) else { continue };
        if let Some(pkg) = CHEAT_PACKAGES.iter().find(|p| name.starts_with(*p)) {
            return Ok(Some(format!("chứa mã của client hack ({})", pkg.trim_end_matches('/'))));
        }
        if name.ends_with(".class") {
            if let Some(m) = normalize_class(&name).filter(|m| CHEAT_MODULES.contains(&m.as_str())) {
                modules.insert(m);
            }
            continue;
        }
        let manifest =
            matches!(name.as_str(), "fabric.mod.json" | "quilt.mod.json" | "META-INF/mods.toml" | "META-INF/neoforge.mods.toml");
        if manifest && f.size() < 1024 * 1024 {
            let mut text = String::new();
            if f.read_to_string(&mut text).is_ok() {
                let (ids, deps) = ids_from_manifest(&name, &text);
                if let Some(r) = ids.iter().find_map(|i| cheat_id(i)) {
                    return Ok(Some(r));
                }
                if let Some(d) = deps.iter().find(|d| CHEAT_IDS.contains(&d.to_ascii_lowercase().as_str())) {
                    return Ok(Some(format!("addon của client hack \"{d}\"")));
                }
            }
        } else if depth < 2 && name.ends_with(".jar") && f.size() < MAX_NESTED_SIZE && nested.len() < MAX_NESTED {
            let mut buf = Vec::with_capacity(f.size() as usize);
            f.read_to_end(&mut buf)?;
            nested.push(buf);
        }
    }
    // Jar lồng (Fabric jar-in-jar): client hack hay giấu mã ở đây.
    for buf in nested {
        if let Ok(Some(r)) = inspect_zip(Cursor::new(buf), depth + 1, modules) {
            return Ok(Some(r));
        }
    }
    Ok(None)
}

/// Kiểm tra một jar. `Some(lý do)` nếu là mod/client gian lận.
pub fn inspect_jar(path: &Path) -> Result<Option<String>> {
    let file = std::fs::File::open(path)?;
    let mut modules = BTreeSet::new();
    if let Some(r) = inspect_zip(std::io::BufReader::new(file), 0, &mut modules)? {
        return Ok(Some(r));
    }
    if modules.len() >= MODULE_THRESHOLD {
        let list: Vec<&str> = modules.iter().map(String::as_str).take(5).collect();
        return Ok(Some(format!("có các module gian lận: {}", list.join(", "))));
    }
    Ok(None)
}

/// Tham số JVM tự thêm không được nạp agent / mod ngoài thư mục mods (cách client hack hay dùng để lách).
pub fn check_jvm_args(args: &str) -> Result<()> {
    let lower = args.to_ascii_lowercase();
    for bad in ["-javaagent", "-agentpath", "-agentlib", "-xbootclasspath", "fabric.addmods", "fabric.loadmods", "fml.coremods"] {
        if lower.contains(bad) {
            return Err(Error::msg(format!(
                "Tham số JVM \"{bad}\" không được phép (có thể dùng để nạp hack). Xoá nó trong Cài đặt hoặc cài đặt phiên bản."
            )));
        }
    }
    Ok(())
}

impl Core {
    fn cheat_quarantine(&self) -> PathBuf {
        self.paths.quarantine_dir().join("cheats")
    }

    /// Quét thư mục mods của instance, chuyển mod gian lận vào cách ly. Gọi trước mỗi lần chơi; không tắt được.
    pub async fn enforce_anticheat(&self, instance_id: &str) -> Result<Vec<CheatHit>> {
        crate::instances::validate_id(instance_id)?;
        let dir = self.paths.game_dir(instance_id).join("mods");
        let jail = self.cheat_quarantine();
        tokio::task::spawn_blocking(move || quarantine_cheats(&dir, &jail))
            .await
            .map_err(|e| Error::msg(e.to_string()))?
    }
}

/// Chuyển mọi jar gian lận trong `mods` (kể cả file đang tắt `.jar.disabled`, tránh bật lại sau) vào `jail`.
pub fn quarantine_cheats(mods: &Path, jail: &Path) -> Result<Vec<CheatHit>> {
    let mut hits = Vec::new();
    let Ok(rd) = std::fs::read_dir(mods) else { return Ok(hits) };
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let lower = name.to_ascii_lowercase();
        if !(lower.ends_with(".jar") || lower.ends_with(".jar.disabled")) || !e.path().is_file() {
            continue;
        }
        let reason = match inspect_jar(&e.path()) {
            Ok(Some(r)) => r,
            Ok(None) => continue,
            // Jar hỏng thì Fabric cũng không nạp được; để launcher/scanner xử lý.
            Err(err) => {
                log::warn!("Chống gian lận: không đọc được {name}: {err}");
                continue;
            }
        };
        std::fs::create_dir_all(jail)?;
        let dest = jail.join(format!("{}-{name}", chrono::Utc::now().format("%Y%m%d%H%M%S")));
        if std::fs::rename(e.path(), &dest).is_err() {
            std::fs::copy(e.path(), &dest)?;
            std::fs::remove_file(e.path())?;
        }
        log::warn!("Chống gian lận: đã vô hiệu hoá {name} — {reason}");
        hits.push(CheatHit { file: name, reason });
    }
    Ok(hits)
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    fn jar(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut buf = Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut buf);
            for (n, d) in entries {
                z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
                z.write_all(d).unwrap();
            }
            z.finish().unwrap();
        }
        buf.into_inner()
    }

    fn check(entries: &[(&str, &[u8])]) -> Option<String> {
        let mut m = BTreeSet::new();
        let r = inspect_zip(Cursor::new(jar(entries)), 0, &mut m).unwrap();
        r.or_else(|| (m.len() >= MODULE_THRESHOLD).then(|| "modules".into()))
    }

    #[test]
    fn known_client_ids_are_caught() {
        assert!(check(&[("fabric.mod.json", br#"{"id":"meteor-client"}"#)]).is_some());
        assert!(check(&[("fabric.mod.json", br#"{"id":"my-killaura-mod"}"#)]).is_some());
        assert!(check(&[("fabric.mod.json", br#"{"id":"addon","depends":{"meteor-client":"*"}}"#)]).is_some());
        assert!(check(&[("net/ccbluex/liquidbounce/Main.class", b"x")]).is_some());
    }

    #[test]
    fn renamed_client_caught_by_modules() {
        let r = check(&[
            ("fabric.mod.json", br#"{"id":"totally-legit"}"#),
            ("a/b/combat/KillAura.class", b"x"),
            ("a/b/world/ModuleScaffold.class", b"x"),
            ("a/b/render/XrayHack.class", b"x"),
        ]);
        assert!(r.is_some());
        // Nằm trong jar lồng cũng bị bắt.
        let inner = jar(&[("fabric.mod.json", br#"{"id":"wurst"}"#)]);
        assert!(check(&[("fabric.mod.json", br#"{"id":"outer"}"#), ("META-INF/jars/inner.jar", &inner)]).is_some());
    }

    #[test]
    fn freecam_and_normal_mods_pass() {
        assert!(check(&[("fabric.mod.json", br#"{"id":"freecam"}"#), ("x/Freecam.class", b"x")]).is_none());
        assert!(check(&[("fabric.mod.json", br#"{"id":"sodium"}"#), ("x/Velocity.class", b"x")]).is_none());
        // Một hai class trùng tên không đủ kết luận.
        assert!(check(&[("fabric.mod.json", br#"{"id":"hud"}"#), ("x/Tracers.class", b"x")]).is_none());
        assert!(check(&[("META-INF/mods.toml", b"[[mods]]\nmodId=\"jei\"\n[[dependencies.jei]]\nmodId=\"forge\"")]).is_none());
    }

    #[test]
    fn quarantine_moves_only_cheats() {
        let root = std::env::temp_dir().join(format!("luna-ac-{}", std::process::id()));
        let mods = root.join("mods");
        let jail = root.join("jail");
        std::fs::create_dir_all(&mods).unwrap();
        std::fs::write(mods.join("meteor.jar"), jar(&[("fabric.mod.json", br#"{"id":"meteor-client"}"#)])).unwrap();
        std::fs::write(mods.join("wurst.jar.disabled"), jar(&[("fabric.mod.json", br#"{"id":"wurst"}"#)])).unwrap();
        std::fs::write(mods.join("freecam.jar"), jar(&[("fabric.mod.json", br#"{"id":"freecam"}"#)])).unwrap();
        std::fs::write(mods.join("sodium.jar"), jar(&[("fabric.mod.json", br#"{"id":"sodium"}"#)])).unwrap();
        let hits = quarantine_cheats(&mods, &jail).unwrap();
        let mut names: Vec<_> = hits.iter().map(|h| h.file.as_str()).collect();
        names.sort();
        assert_eq!(names, ["meteor.jar", "wurst.jar.disabled"]);
        assert!(mods.join("freecam.jar").exists() && mods.join("sodium.jar").exists());
        assert!(!mods.join("meteor.jar").exists());
        assert_eq!(std::fs::read_dir(&jail).unwrap().count(), 2);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn jvm_agents_blocked() {
        assert!(check_jvm_args("-XX:+UseG1GC -javaagent:hack.jar").is_err());
        assert!(check_jvm_args("-Dfabric.addMods=C:/x.jar").is_err());
        assert!(check_jvm_args("-XX:+UseG1GC -Xss2m").is_ok());
    }
}
