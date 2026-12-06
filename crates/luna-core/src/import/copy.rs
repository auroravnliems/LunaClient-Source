//! Lập kế hoạch + thực hiện việc chép mod và cài đặt từ thư mục của launcher khác vào instance mới.
//!
//! Quy tắc an toàn (yêu cầu bảo mật, không có ngoại lệ):
//! - KHÔNG BAO GIỜ chép file tài khoản / token của launcher khác (`launcher_accounts*.json`, `launcher_profiles.json`,
//!   `accounts.json`, `TlauncherProfiles.json`, `*.lunarclient`, `usercache.json`, …) — xem [`is_sensitive`].
//! - Không đi theo liên kết tượng trưng (symlink / junction) để khỏi chép nhầm thứ nằm ngoài thư mục nguồn.

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

use super::{ModFile, Reporter, Skipped, infer};
use crate::{anticheat, instances::Loader};

/// File cài đặt đơn lẻ ở thư mục game.
pub(super) const SETTING_FILES: &[&str] = &["options.txt", "optionsof.txt", "optionsshaders.txt", "servers.dat"];
/// Thư mục cài đặt khi nguồn có thư mục game riêng cho từng phiên bản (Prism, CurseForge, `.minecraft`…).
pub(super) const FULL_DIRS: &[&str] = &["config", "resourcepacks", "shaderpacks"];
/// Thư mục cài đặt khi nguồn chỉ cho mod (Lunar, Feather, LabyMod…): `config/` ở `.minecraft` không phải của nó.
pub(super) const BASIC_DIRS: &[&str] = &["resourcepacks", "shaderpacks"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stage {
    Mods,
    Settings,
    Saves,
}

impl Stage {
    pub(super) fn key(self) -> &'static str {
        match self {
            Stage::Mods => "mods",
            Stage::Settings => "settings",
            Stage::Saves => "saves",
        }
    }
}

#[derive(Debug, Clone)]
pub(super) struct Job {
    pub src: PathBuf,
    pub dst: PathBuf,
    pub stage: Stage,
    /// Thế giới (thư mục con của `saves/`) mà file thuộc về.
    pub world: Option<String>,
}

/// File tài khoản / token / phiên đăng nhập của launcher: không bao giờ được chép.
pub(super) fn is_sensitive(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    matches!(
        n.as_str(),
        "accounts.json"
            | "launcher_profiles.json"
            | "tlauncherprofiles.json"
            | "tlauncher_profiles.json"
            | "usercache.json"
            | "usernamecache.json"
            | "auth.json"
            | "session.json"
            | "token.json"
            | "tokens.json"
            | "clientid_v2.txt"
    ) || n.starts_with("launcher_accounts")
        || n.starts_with("launcher_msa")
        || n.starts_with("launcher_entitlements")
        || n.contains("credential")
        || n.ends_with(".lunarclient")
}

/// File của chính LunaClient/mod giao diện: nguồn nào cũng không được mang cấu hình này sang.
fn is_own_file(name: &str) -> bool {
    name.to_ascii_lowercase().starts_with("lunaclient")
}

fn io_reason(e: &std::io::Error) -> String {
    // 32 = ERROR_SHARING_VIOLATION, 33 = ERROR_LOCK_VIOLATION (Windows).
    if matches!(e.raw_os_error(), Some(32 | 33)) {
        "đang bị chương trình khác khoá (đóng game / launcher nguồn rồi nhập lại)".into()
    } else {
        format!("không chép được ({e})")
    }
}

/// Dò đệ quy `src`, thêm mọi file vào `jobs` (bỏ file nhạy cảm, symlink). `world` = lấy tên thư mục cấp một làm thế giới.
pub(super) fn plan_tree(
    src: &Path,
    dst: &Path,
    stage: Stage,
    by_world: bool,
    jobs: &mut Vec<Job>,
    skipped: &mut Vec<Skipped>,
) {
    let mut stack = vec![(src.to_path_buf(), dst.to_path_buf(), None::<String>)];
    while let Some((s, d, world)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&s) else { continue };
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_symlink() {
                continue;
            }
            let name = e.file_name().to_string_lossy().into_owned();
            if ft.is_dir() {
                let w = world.clone().or_else(|| by_world.then(|| name.clone()));
                stack.push((e.path(), d.join(&name), w));
            } else if ft.is_file() {
                if is_sensitive(&name) {
                    skipped.push(Skipped {
                        file: name,
                        reason: "file tài khoản / đăng nhập — không bao giờ được chép".into(),
                    });
                } else if stage == Stage::Settings && is_own_file(&name) {
                    // Cấu hình mod giao diện của chính launcher này: do launcher ghi, không lấy từ nơi khác.
                } else if name.eq_ignore_ascii_case("session.lock") {
                    // Khoá của game đang chạy, không có giá trị.
                } else {
                    jobs.push(Job { src: e.path(), dst: d.join(&name), stage, world: world.clone() });
                }
            }
        }
    }
}

/// Cài đặt: file lẻ + thư mục theo `dirs`. Chỉ lấy cái có thật.
pub(super) fn plan_settings(
    game: &Path,
    dst_game: &Path,
    dirs: &[&str],
    jobs: &mut Vec<Job>,
    skipped: &mut Vec<Skipped>,
) {
    for f in SETTING_FILES {
        let src = game.join(f);
        if src.is_file() {
            jobs.push(Job { src, dst: dst_game.join(f), stage: Stage::Settings, world: None });
        }
    }
    for d in dirs {
        let src = game.join(d);
        if src.is_dir() {
            plan_tree(&src, &dst_game.join(d), Stage::Settings, false, jobs, skipped);
        }
    }
}

/// Lọc mod: bỏ mod gian lận (launcher sẽ chặn), mod sai loader, mod trùng tên, jar hỏng.
pub(super) fn plan_mods(
    mods: &[ModFile],
    dst_mods: &Path,
    loader: Loader,
    mc: &str,
    rep: &Reporter,
    jobs: &mut Vec<Job>,
    skipped: &mut Vec<Skipped>,
) {
    let total = mods.len() as u64;
    let step = (total / 100).max(1);
    for (i, m) in mods.iter().enumerate() {
        let done = i as u64 + 1;
        if done == 1 || done == total || done.is_multiple_of(step) {
            rep.emit("check", done, total);
        }
        let skip = |reason: String, skipped: &mut Vec<Skipped>| skipped.push(Skipped { file: m.name.clone(), reason });
        match anticheat::inspect_jar(&m.path) {
            Ok(Some(why)) => {
                skip(format!("launcher chặn mod gian lận: {why}"), skipped);
                continue;
            }
            Ok(None) => {}
            Err(_) => {
                skip("jar hỏng, không đọc được".into(), skipped);
                continue;
            }
        }
        match infer::inspect_jar(&m.path) {
            Some(info) if !infer::compatible(&info, loader, mc) => {
                let has: Vec<&str> = info.loaders.iter().map(|l| l.label()).collect();
                skip(format!("mod dành cho {} nên không chạy trên {}", has.join("/"), loader.label()), skipped);
                continue;
            }
            Some(_) => {}
            None => {
                skip("jar hỏng, không đọc được".into(), skipped);
                continue;
            }
        }
        jobs.push(Job { src: m.path.clone(), dst: dst_mods.join(&m.name), stage: Stage::Mods, world: None });
    }
}

#[derive(Debug, Default)]
pub(super) struct Outcome {
    pub mods: u32,
    pub settings: u32,
    pub saves_files: u32,
    pub failed_worlds: HashSet<String>,
}

/// Chép lần lượt từng file. File lỗi (đang bị khoá, hỏng…) bị bỏ qua và ghi lại, không làm hỏng cả lượt nhập.
pub(super) async fn execute(jobs: &[Job], rep: &Reporter, skipped: &mut Vec<Skipped>) -> Outcome {
    let mut out = Outcome::default();
    let total = jobs.len() as u64;
    let step = (total / 150).max(1);
    for (i, job) in jobs.iter().enumerate() {
        let done = i as u64 + 1;
        if done == 1 || done == total || done.is_multiple_of(step) {
            rep.emit(job.stage.key(), done, total);
        }
        let res = async {
            if let Some(parent) = job.dst.parent() {
                tokio::fs::create_dir_all(parent).await?;
            }
            tokio::fs::copy(&job.src, &job.dst).await
        }
        .await;
        match res {
            Ok(_) => match job.stage {
                Stage::Mods => out.mods += 1,
                Stage::Settings => out.settings += 1,
                Stage::Saves => out.saves_files += 1,
            },
            Err(e) => {
                let name = job.src.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                log::warn!("Nhập launcher khác: bỏ qua {}: {e}", job.src.display());
                skipped.push(Skipped { file: name, reason: io_reason(&e) });
                if let Some(w) = &job.world {
                    out.failed_worlds.insert(w.clone());
                }
                let _ = tokio::fs::remove_file(&job.dst).await;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sensitive_names() {
        for n in [
            "launcher_accounts.json",
            "launcher_accounts_microsoft_store.json",
            "launcher_profiles.json",
            "accounts.json",
            "TlauncherProfiles.json",
            "tlauncher_profiles.json",
            "usercache.json",
            "launcher_msa_credentials_microsoft_store.bin",
            "profile.lunarclient",
        ] {
            assert!(is_sensitive(n), "{n}");
        }
        for n in ["options.txt", "servers.dat", "sodium-options.json", "xaerominimap.txt"] {
            assert!(!is_sensitive(n), "{n}");
        }
    }
}
