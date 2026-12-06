//! Gói "Tối ưu sâu" = Fabulously Optimized (FO) tải thẳng từ Modrinth.
//!
//! Danh sách bản FO đọc từ API lúc cần nên bản game mới (vd. 26.4) tự có tuỳ chọn ngay khi FO phát hành, không cần build lại.
//! Instance dùng FO được kiểm tra bản mới mỗi lần bấm Chơi: có bản mới thì gỡ file của bản cũ rồi cài bản mới
//! (cấu hình mặc định của FO nằm trong `config/modpack_defaults`/YOSBR nên không đè lựa chọn của người chơi).

use std::{
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};

use super::{ContentKind, InstallReport, meta_key};
use crate::{
    Core, Error, Result,
    download::ProgressFn,
    instances::{self, Instance, Loader},
};

/// Giá trị `Instance.modpack` khi người chơi chọn FO lúc tạo phiên bản.
pub const PACK_ID: &str = "fo";
/// Id gói dựng sẵn cũ "Luna Tối ưu" (đã bỏ) — instance chưa kịp cài thì chuyển sang FO.
const LEGACY_PACK_ID: &str = "optimized";
const VERSIONS_URL: &str = "https://api.modrinth.com/v2/project/fabulously-optimized/version";
const CACHE_TTL: Duration = Duration::from_secs(10 * 60);

/// Bản FO mới nhất cho một bản Minecraft.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FoRelease {
    pub game_version: String,
    pub version_id: String,
    pub version_number: String,
    /// release / beta / alpha.
    pub version_type: String,
    #[serde(skip)]
    url: String,
    #[serde(skip)]
    sha1: String,
}

/// FO đã cài trong instance: để biết khi nào có bản mới và gỡ đúng file của bản cũ.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FoInstalled {
    pub version_id: String,
    pub version_number: String,
    /// Đường dẫn tương đối (`mods/…`, `resourcepacks/…`) của file tải theo index của gói.
    #[serde(default)]
    pub files: Vec<String>,
}

#[derive(Deserialize)]
struct ApiVersion {
    id: String,
    version_number: String,
    version_type: String,
    game_versions: Vec<String>,
    loaders: Vec<String>,
    files: Vec<ApiFile>,
}

#[derive(Deserialize)]
struct ApiFile {
    url: String,
    hashes: std::collections::HashMap<String, String>,
    #[serde(default)]
    primary: bool,
}

fn type_rank(t: &str) -> u8 {
    match t {
        "release" => 0,
        "beta" => 1,
        _ => 2,
    }
}

/// API trả bản mới trước. Mỗi bản game lấy bản ổn định nhất (release > beta > alpha), cùng mức thì lấy bản mới hơn.
fn latest_per_game(versions: Vec<ApiVersion>) -> Vec<FoRelease> {
    let mut out: Vec<FoRelease> = Vec::new();
    for v in versions.into_iter().filter(|v| v.loaders.iter().any(|l| l == "fabric")) {
        let Some(file) = v.files.iter().find(|f| f.primary).or(v.files.first()) else { continue };
        let Some(sha1) = file.hashes.get("sha1") else { continue };
        for g in &v.game_versions {
            match out.iter_mut().find(|r| &r.game_version == g) {
                Some(r) if type_rank(&v.version_type) < type_rank(&r.version_type) => {
                    r.version_id = v.id.clone();
                    r.version_number = v.version_number.clone();
                    r.version_type = v.version_type.clone();
                    r.url = file.url.clone();
                    r.sha1 = sha1.clone();
                }
                Some(_) => {}
                None => out.push(FoRelease {
                    game_version: g.clone(),
                    version_id: v.id.clone(),
                    version_number: v.version_number.clone(),
                    version_type: v.version_type.clone(),
                    url: file.url.clone(),
                    sha1: sha1.clone(),
                }),
            }
        }
    }
    out
}

type Cache = Mutex<Option<(Instant, Vec<FoRelease>)>>;

fn cache() -> &'static Cache {
    static CACHE: OnceLock<Cache> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(None))
}

/// Bản FO mới nhất cho từng bản Minecraft (đệm 10 phút).
pub async fn releases(http: &reqwest::Client) -> Result<Vec<FoRelease>> {
    if let Some((at, list)) = cache().lock().expect("fo cache").as_ref()
        && at.elapsed() < CACHE_TTL
    {
        return Ok(list.clone());
    }
    let versions: Vec<ApiVersion> = http
        .get(VERSIONS_URL)
        .timeout(Duration::from_secs(10))
        .send()
        .await?
        .error_for_status()
        .map_err(|e| Error::msg(format!("Không đọc được danh sách Fabulously Optimized: {e}")))?
        .json()
        .await?;
    let list = latest_per_game(versions);
    *cache().lock().expect("fo cache") = Some((Instant::now(), list.clone()));
    Ok(list)
}

pub fn wants_fo(inst: &Instance) -> bool {
    inst.fo.is_some() || matches!(inst.modpack.as_deref(), Some(PACK_ID | LEGACY_PACK_ID))
}

impl Core {
    /// Cài FO lần đầu hoặc cập nhật lên bản mới. Gọi TRƯỚC `prepare_instance` vì bản FO mới có thể cần Fabric Loader mới.
    /// Mất mạng mà FO đã cài thì giữ bản cũ để vẫn chơi được.
    pub async fn sync_fo(&self, inst: &mut Instance, progress: &ProgressFn) -> Result<Option<InstallReport>> {
        if !wants_fo(inst) {
            return Ok(None);
        }
        if inst.loader != Loader::Fabric {
            return Err(Error::msg("Fabulously Optimized chỉ chạy trên Fabric"));
        }
        let release = match releases(&self.http).await {
            Ok(list) => list.into_iter().find(|r| r.game_version == inst.game_version),
            Err(e) if inst.fo.is_some() => {
                log::warn!("Không kiểm tra được bản FO mới ({e}) — giữ bản đang cài");
                return Ok(None);
            }
            Err(e) => return Err(e),
        };
        let Some(release) = release else {
            if inst.fo.is_some() {
                return Ok(None);
            }
            return Err(Error::msg(format!("Fabulously Optimized chưa có bản cho Minecraft {}", inst.game_version)));
        };
        if inst.fo.as_ref().is_some_and(|f| f.version_id == release.version_id) {
            return Ok(None);
        }

        crate::download::report(progress, "modpack", 0, 1);
        let bytes = self.http.get(&release.url).send().await?.error_for_status()?.bytes().await?;
        if hex::encode(Sha1::digest(&bytes)) != release.sha1 {
            return Err(Error::msg("File Fabulously Optimized tải về bị hỏng (sai SHA-1), hãy thử lại"));
        }
        let index = super::mrpack::read_index(&bytes)?;

        // Bản FO mới có thể yêu cầu Fabric Loader mới hơn: đổi loader để prepare_instance cài lại.
        if let Some(lv) = index.loader_version.as_ref().filter(|lv| inst.loader_version.as_ref() != Some(lv)) {
            log::info!("FO {} cần Fabric Loader {lv}", release.version_number);
            inst.loader_version = Some(lv.clone());
            inst.version_id = None;
        }

        // Gỡ file của bản FO cũ không còn trong bản mới (kể cả bản người chơi đã tắt `.disabled`).
        let game = self.paths.game_dir(&inst.id);
        if let Some(old) = &inst.fo {
            let mut meta = self.read_meta(&inst.id).await;
            for path in old.files.iter().filter(|p| !index.files.contains(p)) {
                let Some(rel) = super::mrpack::safe_relative(path) else { continue };
                let file = game.join(&rel);
                let _ = tokio::fs::remove_file(&file).await;
                let _ = tokio::fs::remove_file(file.with_file_name(format!(
                    "{}.disabled",
                    rel.file_name().map(|n| n.to_string_lossy()).unwrap_or_default()
                )))
                .await;
                if let (Some(kind), Some(name)) = (kind_of(path), rel.file_name()) {
                    meta.remove(&meta_key(kind, &name.to_string_lossy()));
                }
            }
            self.write_meta(&inst.id, &meta).await?;
        }

        let report = self.install_mrpack(inst, &bytes, progress).await?;
        log::info!(
            "Fabulously Optimized {} → {} ({})",
            inst.fo.as_ref().map_or("chưa cài", |f| f.version_number.as_str()),
            release.version_number,
            inst.id
        );
        inst.fo = Some(FoInstalled {
            version_id: release.version_id,
            version_number: release.version_number,
            files: index.files,
        });
        inst.modpack = None;
        inst.presets_installed = true;
        instances::save(&self.paths, inst).await?;
        Ok(Some(report))
    }
}

fn kind_of(path: &str) -> Option<ContentKind> {
    match path.split('/').next() {
        Some("mods") => Some(ContentKind::Mod),
        Some("shaderpacks") => Some(ContentKind::Shader),
        Some("resourcepacks") => Some(ContentKind::ResourcePack),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(id: &str, number: &str, kind: &str, games: &[&str]) -> ApiVersion {
        ApiVersion {
            id: id.into(),
            version_number: number.into(),
            version_type: kind.into(),
            game_versions: games.iter().map(|g| g.to_string()).collect(),
            loaders: vec!["fabric".into()],
            files: vec![ApiFile {
                url: format!("https://cdn.modrinth.com/{id}.mrpack"),
                hashes: [("sha1".to_owned(), "00".to_owned())].into(),
                primary: true,
            }],
        }
    }

    #[test]
    fn chon_ban_on_dinh_nhat_moi_nhat() {
        // API trả bản mới trước.
        let list = latest_per_game(vec![
            v("a", "15.0.0-beta.2", "beta", &["26.3"]),
            v("b", "14.1.1", "release", &["26.2"]),
            v("c", "14.0.0-alpha.1", "alpha", &["26.2"]),
            v("d", "14.0.0", "release", &["26.2"]),
        ]);
        let get = |g: &str| list.iter().find(|r| r.game_version == g).unwrap().version_number.clone();
        assert_eq!(get("26.3"), "15.0.0-beta.2");
        assert_eq!(get("26.2"), "14.1.1");
    }
}
