//! Horizon: Minecraft Java 26.3 viết lại bằng Rust (https://github.com/horizon-rust/horizon, giấy phép LGPL-3.0),
//! chạy như một "loại game" của launcher theo Launch API chính thức cho launcher bên thứ ba
//! (`docs/api/launch.md`, `launch-guide.md`, `launch-reference.md`).
//!
//! Luồng chạy một instance Horizon (`Core::prepare_horizon` rồi `HorizonLaunch::spawn`):
//! 1. Cổng chủ sở hữu: chỉ tài khoản Microsoft có bản quyền Minecraft Java (offline bị chặn trước mọi việc tải).
//! 2. Bản build: GitHub release `nightly`, xác minh chữ ký Ed25519 (`verify`) + SHA-256 trước khi giải nén (`release`).
//! 3. `--launch-api` của cả hai file chạy (`api`): bản Minecraft cần, Java cần, option được phép truyền.
//! 4. `horizon-prepare --check`; thiếu thì dùng file Mojang (version JSON, client jar, thư viện, asset, server jar,
//!    Java Mojang do launcher quản lý) rồi `--prepare … --complete --progress json` (`runner`).
//! 5. `horizon-client … --session-stdin`, ghi phiên đăng nhập vào stdin (không bao giờ lên dòng lệnh/log).
//!
//! Thông báo bản quyền: Horizon là dự án fan không chính thức, không liên kết với Mojang/Microsoft; bản build giữ nguyên
//! file `LICENSE` (LGPL-3.0) và `PLAY.txt` trong thư mục build. Launcher chỉ chạy file thực thi đó như chương trình riêng.

pub mod api;
pub mod luna;
pub mod mods;
pub mod release;
pub mod runner;
pub mod verify;

use std::{
    path::{Path, PathBuf},
    sync::OnceLock,
    time::Duration,
};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use self::{
    api::{ClientApi, PrepareApi},
    release::{BuildInfo, exe_name},
    runner::{PrepareInputs, RunOptions, RunningClient},
};
use crate::{
    Core, Error, Result,
    auth::LaunchAuth,
    download::{self, ProgressFn, Task},
    instances::{self, Instance, Loader},
    java, libraries,
    mojang::{JavaVersion, VersionJson},
    paths::{Paths, write_atomic},
};

/// Bản Minecraft mà Horizon nhắm tới khi chưa cài bản build nào để hỏi (dùng làm `gameVersion` của instance mới;
/// mỗi lần chơi launcher đồng bộ lại theo `minecraft` thật của `--launch-api`).
pub const DEFAULT_MINECRAFT: &str = "26.3";
/// Ghi chú giấy phép/nguồn gốc hiển thị cho người dùng.
pub const NOTICE: &str = "Horizon là dự án mã nguồn mở không chính thức (LGPL-3.0, github.com/horizon-rust/horizon), không liên kết với Mojang Studios hay Microsoft. Cần tài khoản Microsoft sở hữu Minecraft: Java Edition.";
/// Chỉ kiểm tra bản mới tối đa mỗi chừng này (Nightly ra khoảng một lần mỗi đêm).
const UPDATE_CHECK_EVERY: Duration = Duration::from_secs(6 * 3600);
/// Game chạy ít nhất chừng này giây (hoặc thoát mã 0) thì coi như bản build mới "chạy được một lần".
pub const RAN_OK_AFTER_SECS: u64 = 30;

// ───────────────────────── trạng thái ─────────────────────────

/// `horizon/state.json`: bản đang dùng, bản trước (giữ tới khi bản mới chạy được), bản đã chạy được.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HorizonState {
    #[serde(default)]
    pub current: Option<String>,
    #[serde(default)]
    pub previous: Option<String>,
    /// Các bản đã chạy được ít nhất một lần.
    #[serde(default)]
    pub validated: Vec<String>,
    /// Bản đã chuẩn bị thất bại nên không cài lại tự động.
    #[serde(default)]
    pub rejected: Vec<String>,
    #[serde(default)]
    pub last_check: Option<DateTime<Utc>>,
    /// Bản Minecraft mà bản build hiện tại cần (từ `--launch-api` lần gần nhất).
    #[serde(default)]
    pub minecraft: Option<String>,
}

async fn load_state(paths: &Paths) -> HorizonState {
    match tokio::fs::read(paths.horizon_state_file()).await {
        Ok(b) => serde_json::from_slice(&b).unwrap_or_else(|e| {
            log::warn!("horizon/state.json hỏng ({e}), đặt lại");
            HorizonState::default()
        }),
        Err(_) => HorizonState::default(),
    }
}

async fn save_state(paths: &Paths, st: &HorizonState) -> Result<()> {
    write_atomic(&paths.horizon_state_file(), &serde_json::to_vec_pretty(st)?).await
}

/// Một bản build đã cài sẵn trên đĩa.
#[derive(Debug, Clone)]
pub struct InstalledBuild {
    pub info: BuildInfo,
    pub dir: PathBuf,
}

impl InstalledBuild {
    pub fn client_exe(&self) -> PathBuf {
        self.dir.join(exe_name("horizon-client"))
    }
    pub fn prepare_exe(&self) -> PathBuf {
        self.dir.join(exe_name("horizon-prepare"))
    }
}

async fn load_build(paths: &Paths, version: &str) -> Option<InstalledBuild> {
    if !api::is_safe_name(version) {
        return None;
    }
    let dir = paths.horizon_build_dir(version);
    let info: BuildInfo = serde_json::from_slice(&tokio::fs::read(dir.join("build.json")).await.ok()?).ok()?;
    Some(InstalledBuild { info, dir })
}

/// Trạng thái Horizon cho giao diện.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HorizonStatus {
    pub installed: bool,
    pub version: Option<String>,
    pub title: Option<String>,
    /// Bản Minecraft Horizon dùng (bản build đã cài, không thì mặc định `26.3`).
    pub minecraft: String,
    /// Bản build đã chạy được ít nhất một lần.
    pub validated: bool,
    pub notice: &'static str,
}

/// Một lượt chuẩn bị xong, sẵn sàng chạy `horizon-client`.
#[derive(Debug, Clone)]
pub struct HorizonLaunch {
    pub build: InstalledBuild,
    /// File chạy game: bản Luna (`luna::`, giao diện LunaClient) nếu có cho đúng bản build, không thì bản chính thức.
    pub client_exe: PathBuf,
    /// `client_exe` là bản Luna.
    pub luna_ui: bool,
    pub client_api: ClientApi,
    pub resources: PathBuf,
    pub game_dir: PathBuf,
}

impl HorizonLaunch {
    /// `--home` = thư mục game của instance (log ở `logs/latest.log`, báo cáo lỗi ở `crash-reports/`).
    pub fn run_options(
        &self,
        width: Option<u32>,
        height: Option<u32>,
        join_server: Option<String>,
        older_servers: bool,
    ) -> RunOptions {
        RunOptions {
            resources: self.resources.clone(),
            game_dir: self.game_dir.clone(),
            home: self.game_dir.clone(),
            width,
            height,
            join_server,
            older_servers,
            bridge: None,
        }
    }

    pub async fn spawn(&self, auth: &LaunchAuth, opts: &RunOptions) -> Result<RunningClient> {
        runner::spawn_client(&self.client_exe, &self.build.dir, &self.client_api, opts, auth).await
    }
}

/// Kết quả `Core::horizon_prepare_resources`.
#[derive(Debug, Clone)]
pub struct Ready {
    pub client_api: ClientApi,
    pub prepare_api: PrepareApi,
    pub resources: PathBuf,
}

/// Ghim phiên bản Minecraft trong `research-lock.json` của bản build (mọi file game phải khớp checksum đã ghim).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResearchPin {
    pub minecraft: String,
    /// SHA-1 của version JSON mà Horizon đã nghiên cứu. Mojang đôi khi đăng lại version JSON (đổi `assetIndex`),
    /// nên bản mới nhất trong manifest có thể KHÔNG khớp: luôn tải đúng bản đã ghim theo SHA-1 (địa chỉ theo nội dung).
    pub manifest_sha1: String,
}

impl ResearchPin {
    pub fn parse(json: &str) -> Result<Self> {
        let v: serde_json::Value = serde_json::from_str(json)
            .map_err(|e| Error::msg(format!("research-lock.json của Horizon không đọc được: {e}")))?;
        let m = &v["minecraft"];
        let (Some(minecraft), Some(sha1)) = (m["version"].as_str(), m["manifest_sha1"].as_str()) else {
            return Err(Error::msg(
                "research-lock.json của Horizon thiếu minecraft.version hoặc minecraft.manifest_sha1",
            ));
        };
        if !api::is_safe_name(minecraft) || sha1.len() != 40 || !sha1.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(Error::msg("research-lock.json của Horizon có giá trị không hợp lệ"));
        }
        Ok(Self { minecraft: minecraft.to_owned(), manifest_sha1: sha1.to_ascii_lowercase() })
    }

    pub async fn read(build_dir: &Path) -> Result<Self> {
        let text = tokio::fs::read_to_string(build_dir.join("research-lock.json"))
            .await
            .map_err(|e| Error::msg(format!("Bản Horizon thiếu research-lock.json: {e}")))?;
        Self::parse(&text)
    }

    /// Địa chỉ version JSON đã ghim trên máy chủ Mojang (đường dẫn theo SHA-1 nên không đổi).
    pub fn version_json_url(&self) -> String {
        format!("https://piston-meta.mojang.com/v1/packages/{}/{}.json", self.manifest_sha1, self.minecraft)
    }
}

fn lock() -> &'static tokio::sync::Mutex<()> {
    static LOCK: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| tokio::sync::Mutex::new(()))
}

/// Chọn component Java của Mojang cho `java_major` mà Horizon yêu cầu: ưu tiên component trong version JSON nếu đúng bản.
pub fn java_component(vanilla: Option<&JavaVersion>, major: u32) -> Result<String> {
    if let Some(j) = vanilla
        && j.major_version == major
    {
        return Ok(j.component.clone());
    }
    Ok(match major {
        8 => "jre-legacy",
        17 => "java-runtime-gamma",
        21 => "java-runtime-delta",
        25 => "java-runtime-epsilon",
        _ => return Err(Error::msg(format!("Horizon cần Java {major} mà launcher chưa biết tải từ Mojang"))),
    }
    .to_owned())
}

/// Lỗi kèm cờ "lỗi do bản build" (đáng để lùi về bản trước) hay do môi trường (mạng, ổ đĩa).
type Blame<T> = std::result::Result<T, (Error, bool)>;

impl Core {
    pub async fn horizon_status(&self) -> HorizonStatus {
        let st = load_state(&self.paths).await;
        let build = match &st.current {
            Some(v) => load_build(&self.paths, v).await,
            None => None,
        };
        HorizonStatus {
            installed: build.is_some(),
            version: build.as_ref().map(|b| b.info.version.clone()),
            title: build.as_ref().map(|b| b.info.title.clone()),
            minecraft: st.minecraft.clone().unwrap_or_else(|| DEFAULT_MINECRAFT.to_owned()),
            validated: build.as_ref().is_some_and(|b| st.validated.contains(&b.info.version)),
            notice: NOTICE,
        }
    }

    /// Bản build đang dùng; có `check_update` thì (tối đa vài giờ một lần) xem có Nightly mới không và cài nếu có.
    /// Mất mạng / bản mới lỗi mà đã có bản cũ thì dùng bản cũ.
    pub async fn horizon_ensure_build(&self, progress: &ProgressFn, check_update: bool) -> Result<InstalledBuild> {
        let mut st = load_state(&self.paths).await;
        let current = match &st.current {
            Some(v) => load_build(&self.paths, v).await,
            None => None,
        };
        let due = check_update
            && st.last_check.is_none_or(|t| {
                Utc::now().signed_duration_since(t).to_std().map(|d| d >= UPDATE_CHECK_EVERY).unwrap_or(true)
            });
        // Horizon bản Luna ghim một Nightly: chỉ dùng đúng bản đó, không tự nhảy sang Nightly mới hơn (exe Luna chỉ chạy
        // với bản đã build). Manifest là tệp nhỏ trên máy chủ của mình nên đọc mỗi lần chơi (không chờ hạn 6 giờ như GitHub),
        // để bản Luna mới phát hành tới ngay. Bản ghim từng chuẩn bị lỗi trên máy này thì bỏ ghim, đi đường cũ.
        if let Some(pin) = self.horizon_luna_manifest(check_update).await
            && !st.rejected.contains(&pin.version)
        {
            if let Some(c) = current.as_ref().filter(|c| c.info.version == pin.version) {
                return Ok(c.clone());
            }
            let installed = match load_build(&self.paths, &pin.version).await {
                Some(b) => Ok((b.info, b.dir)),
                None => self.horizon_install_pinned(&pin, progress).await,
            };
            match installed {
                Ok((info, dir)) => {
                    st.previous = current.as_ref().map(|c| c.info.version.clone()).filter(|v| *v != info.version);
                    st.current = Some(info.version.clone());
                    save_state(&self.paths, &st).await?;
                    return Ok(InstalledBuild { info, dir });
                }
                Err(e) => {
                    log::warn!("Không cài được Horizon {} đã ghim cho bản Luna ({e})", pin.version);
                    if let Some(c) = current {
                        return Ok(c);
                    }
                    // Chưa có bản nào: cài Nightly mới nhất (giao diện gốc) để vẫn chơi được.
                }
            }
        }
        if let (Some(c), false) = (&current, due) {
            return Ok(c.clone());
        }
        let latest = match release::fetch_latest(&self.http).await {
            Ok(r) => r,
            Err(e) => {
                return current.ok_or(e).inspect(|_| log::warn!("Không kiểm tra được bản Horizon mới, dùng bản đã cài"));
            }
        };
        st.last_check = Some(Utc::now());
        if current.as_ref().is_some_and(|c| c.info.version == latest.version) {
            let _ = save_state(&self.paths, &st).await;
            return Ok(current.expect("vừa kiểm tra"));
        }
        if st.rejected.contains(&latest.version) {
            let _ = save_state(&self.paths, &st).await;
            return current.ok_or_else(|| {
                Error::msg("Bản Horizon mới nhất từng chuẩn bị thất bại trên máy này và chưa có bản nào khác. Thử lại sau khi Horizon ra bản mới.")
            });
        }
        match release::install(&self.http, &self.paths, &latest, progress).await {
            Ok((info, dir)) => {
                st.previous = current.as_ref().map(|c| c.info.version.clone()).filter(|v| *v != info.version);
                st.current = Some(info.version.clone());
                save_state(&self.paths, &st).await?;
                Ok(InstalledBuild { info, dir })
            }
            Err(e) => match current {
                Some(c) => {
                    log::warn!("Không cài được bản Horizon mới {} ({e}), dùng bản đã cài", latest.version);
                    let _ = save_state(&self.paths, &st).await;
                    Ok(c)
                }
                None => Err(e),
            },
        }
    }

    /// Tải file game Mojang mà `horizon-prepare` đọc (version JSON, client jar, thư viện, asset, server jar, Java).
    /// Cả launcher chính thức cũng cần đúng những file này; không cần đăng nhập để tải từ máy chủ Mojang công khai.
    async fn horizon_game_files(
        &self,
        build: &InstalledBuild,
        papi: &PrepareApi,
        output: &Path,
        progress: &ProgressFn,
    ) -> Result<PrepareInputs> {
        let mc = papi.minecraft.as_str();
        download::report(progress, "version", 0, 1);
        // Version JSON đúng bản Horizon đã ghim (không lấy bản mới nhất trong manifest, xem `ResearchPin`), để riêng trong
        // `horizon/versions/` kẻo đè lên file dùng chung của các instance vanilla.
        let pin = ResearchPin::read(&build.dir).await?;
        if pin.minecraft != mc {
            return Err(Error::msg(format!(
                "research-lock.json ghim Minecraft {} nhưng horizon-prepare cần {mc}",
                pin.minecraft
            )));
        }
        let version_json = self.paths.horizon_version_json(mc);
        download::download_one(
            &self.http,
            &Task {
                url: pin.version_json_url(),
                path: version_json.clone(),
                sha1: Some(pin.manifest_sha1.clone()),
                size: None,
            },
        )
        .await?;
        let version: VersionJson = serde_json::from_slice(&tokio::fs::read(&version_json).await?)?;
        download::report(progress, "version", 1, 1);

        let component = java_component(version.java_version.as_ref(), papi.java_major)?;
        let java_exe = java::ensure_runtime(&self.http, &self.paths, &component, progress).await?;
        let java_home = java_exe
            .parent()
            .and_then(Path::parent)
            .map(Path::to_path_buf)
            .ok_or_else(|| Error::msg("Không xác định được thư mục Java Mojang"))?;

        let client_jar = self.paths.version_jar(mc);
        let libs = libraries::resolve(&self.paths, &version);
        let mut tasks = libs.tasks;
        let dl = version.downloads.as_ref();
        let client = dl
            .and_then(|d| d.client.as_ref())
            .ok_or_else(|| Error::msg(format!("Mojang không có client jar cho Minecraft {mc}")))?;
        tasks.push(Task {
            url: client.url.clone(),
            path: client_jar.clone(),
            sha1: client.sha1.clone(),
            size: client.size,
        });
        download::download_all(&self.http, tasks, "libraries", download::DEFAULT_CONCURRENCY, progress).await?;
        if !client_jar.is_file() {
            return Err(Error::msg(format!("Thiếu file game {}", client_jar.display())));
        }
        crate::assets::prepare(&self.http, &self.paths, &version, &self.paths.horizon_dir(), progress).await?;

        // Server jar: chỉ tải khi thật sự cần chuẩn bị (tức đã qua cổng chủ sở hữu ở `prepare_horizon`).
        let server = dl
            .and_then(|d| d.server.as_ref())
            .ok_or_else(|| Error::msg(format!("Mojang không có server jar cho Minecraft {mc}")))?;
        let server_jar = self.paths.horizon_server_jar(mc);
        download::download_all(
            &self.http,
            vec![Task {
                url: server.url.clone(),
                path: server_jar.clone(),
                sha1: server.sha1.clone(),
                size: server.size,
            }],
            "server",
            1,
            progress,
        )
        .await?;

        Ok(PrepareInputs {
            server_jar,
            version_json,
            client_jar,
            libraries_dir: self.paths.libraries_dir(),
            assets_dir: self.paths.assets_dir(),
            java_home,
            output: output.to_path_buf(),
        })
    }

    async fn horizon_resources_inner(&self, build: &InstalledBuild, progress: &ProgressFn) -> Blame<Ready> {
        let blame_build = |e: Error| (e, true);
        let client_api = api::parse_client(&api::query(&build.client_exe(), &build.dir).await.map_err(blame_build)?)
            .map_err(blame_build)?;
        let prepare_api = api::parse_prepare(&api::query(&build.prepare_exe(), &build.dir).await.map_err(blame_build)?)
            .map_err(blame_build)?;
        if client_api.minecraft != prepare_api.minecraft {
            return Err((
                Error::msg(format!(
                    "Bản Horizon không nhất quán: horizon-client dùng Minecraft {} nhưng horizon-prepare cần {}",
                    client_api.minecraft, prepare_api.minecraft
                )),
                true,
            ));
        }
        {
            let mut st = load_state(&self.paths).await;
            if st.minecraft.as_deref() != Some(prepare_api.minecraft.as_str()) {
                st.minecraft = Some(prepare_api.minecraft.clone());
                let _ = save_state(&self.paths, &st).await;
            }
        }
        let output = self.paths.horizon_prepared_dir(&build.info.version);
        let prepare_exe = build.prepare_exe();
        // Trước mỗi lần chơi: --check (nhanh, không đọc file game). Đủ rồi thì khỏi tải/chuẩn bị gì.
        if runner::run_check(&prepare_exe, &build.dir, &prepare_api, &output).await.map_err(blame_build)? {
            return Ok(Ready { client_api, prepare_api, resources: output });
        }
        let inputs = self.horizon_game_files(build, &prepare_api, &output, progress).await.map_err(|e| (e, false))?;
        tokio::fs::create_dir_all(&output).await.map_err(|e| (e.into(), false))?;
        let args = runner::prepare_args(&prepare_api, &inputs).map_err(blame_build)?;
        let started = std::time::Instant::now();
        runner::run_prepare(&prepare_exe, &build.dir, &args, progress).await.map_err(blame_build)?;
        log::info!("horizon-prepare xong sau {:.0}s", started.elapsed().as_secs_f32());
        if !runner::run_check(&prepare_exe, &build.dir, &prepare_api, &output).await.map_err(blame_build)? {
            return Err((Error::msg("Đã chuẩn bị xong nhưng horizon-prepare --check vẫn báo thiếu tài nguyên"), true));
        }
        Ok(Ready { client_api, prepare_api, resources: output })
    }

    /// Hỏi `--launch-api` rồi bảo đảm tài nguyên đã chuẩn bị (không kiểm tra tài khoản).
    ///
    /// CHỈ gọi sau khi đã qua cổng chủ sở hữu (`runner::owner_gate`): hàm này tải file game và server jar của Mojang.
    /// Dùng cho công cụ kiểm thử; launcher luôn đi qua [`Core::prepare_horizon`].
    pub async fn horizon_prepare_resources(&self, build: &InstalledBuild, progress: &ProgressFn) -> Result<Ready> {
        self.horizon_resources_inner(build, progress).await.map_err(|(e, _)| e)
    }

    /// Chuẩn bị mọi thứ để chạy instance Horizon: cổng chủ sở hữu → bản build → tài nguyên → đồng bộ bản game.
    pub async fn prepare_horizon(
        &self,
        inst: &mut Instance,
        auth: &LaunchAuth,
        progress: &ProgressFn,
    ) -> Result<HorizonLaunch> {
        if inst.loader != Loader::Horizon {
            return Err(Error::msg("Instance này không phải Horizon"));
        }
        // Cổng chủ sở hữu trước mọi việc tải (Horizon không tải file Mojang cho người không sở hữu game).
        runner::owner_gate(auth)?;
        let _guard = lock().lock().await;

        let mut build = self.horizon_ensure_build(progress, true).await?;
        let ready = loop {
            match self.horizon_resources_inner(&build, progress).await {
                Ok(r) => break r,
                Err((e, blame)) => {
                    // Bản mới chuẩn bị lỗi mà còn bản trước thì lùi về bản trước.
                    let mut st = load_state(&self.paths).await;
                    let prev = match (&st.previous, blame && st.current.as_deref() == Some(build.info.version.as_str()))
                    {
                        (Some(p), true) => load_build(&self.paths, p).await,
                        _ => None,
                    };
                    let Some(prev) = prev else { return Err(e) };
                    log::warn!("Bản Horizon {} lỗi ({e}), lùi về {}", build.info.version, prev.info.version);
                    st.rejected.push(build.info.version.clone());
                    st.current = Some(prev.info.version.clone());
                    st.previous = None;
                    save_state(&self.paths, &st).await?;
                    build = prev;
                }
            }
        };
        if inst.game_version != ready.prepare_api.minecraft {
            inst.game_version = ready.prepare_api.minecraft.clone();
            instances::save(&self.paths, inst).await?;
        }
        let game_dir = self.paths.game_dir(&inst.id);
        tokio::fs::create_dir_all(&game_dir).await?;
        let luna = self.horizon_luna_client(&build, progress).await;
        let luna_ui = luna.is_some();
        let client_exe = luna.unwrap_or_else(|| build.client_exe());
        Ok(HorizonLaunch { build, client_exe, luna_ui, client_api: ready.client_api, resources: ready.resources, game_dir })
    }

    /// Bản build `version` đã chạy được: ghi nhận, rồi dọn bản cũ và tài nguyên của bản cũ (lỗi xoá chỉ bỏ qua,
    /// vd. Windows đang khoá file của game khác còn chạy bản cũ).
    pub async fn horizon_mark_ran(&self, version: &str) {
        let _guard = lock().lock().await;
        let mut st = load_state(&self.paths).await;
        if !st.validated.iter().any(|v| v == version) {
            st.validated.push(version.to_owned());
        }
        let current = st.current.clone();
        st.validated.retain(|v| v == version || current.as_deref() == Some(v.as_str()));
        let is_current = st.current.as_deref() == Some(version);
        if is_current {
            st.previous = None;
        }
        let _ = save_state(&self.paths, &st).await;
        if !is_current {
            return;
        }
        for root in [self.paths.horizon_builds_dir(), self.paths.horizon_prepared_root()] {
            let Ok(mut rd) = tokio::fs::read_dir(&root).await else { continue };
            while let Ok(Some(e)) = rd.next_entry().await {
                if e.file_name().to_string_lossy() != version {
                    let _ = tokio::fs::remove_dir_all(e.path()).await;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chon_component_java() {
        let j = |c: &str, m| JavaVersion { component: c.into(), major_version: m };
        assert_eq!(java_component(Some(&j("java-runtime-epsilon", 25)), 25).unwrap(), "java-runtime-epsilon");
        // version JSON nói Java khác bản Horizon cần → theo bảng của Mojang.
        assert_eq!(java_component(Some(&j("java-runtime-delta", 21)), 25).unwrap(), "java-runtime-epsilon");
        assert_eq!(java_component(None, 21).unwrap(), "java-runtime-delta");
        assert!(java_component(None, 99).is_err());
    }

    #[test]
    fn doc_research_lock_that() {
        let pin = ResearchPin::parse(include_str!("../../tests/fixtures/horizon/research-lock.json")).unwrap();
        assert_eq!(pin.minecraft, "26.3");
        assert_eq!(pin.manifest_sha1, "11f1aefe473eefba0af62e3286c33b692807b2eb");
        assert_eq!(
            pin.version_json_url(),
            "https://piston-meta.mojang.com/v1/packages/11f1aefe473eefba0af62e3286c33b692807b2eb/26.3.json"
        );
        assert!(ResearchPin::parse("{}").is_err());
        assert!(
            ResearchPin::parse(
                r#"{"minecraft":{"version":"../x","manifest_sha1":"11f1aefe473eefba0af62e3286c33b692807b2e"}}"#
            )
            .is_err()
        );
    }

    #[test]
    fn trang_thai_cu_van_doc_duoc() {
        let st: HorizonState = serde_json::from_str("{}").unwrap();
        assert!(st.current.is_none() && st.validated.is_empty());
        let st: HorizonState = serde_json::from_str(r#"{"current":"nightly-2026-11-18-0b14f8a","khacLa":1}"#).unwrap();
        assert_eq!(st.current.as_deref(), Some("nightly-2026-11-18-0b14f8a"));
    }

    #[tokio::test]
    async fn offline_bi_chan_truoc_moi_viec_tai() {
        // Không có mạng/đĩa nào được đụng tới: cổng chặn ngay.
        let root = std::env::temp_dir().join(format!("luna-hz-gate-{}", uuid::Uuid::new_v4().simple()));
        let core = Core::new(Paths::new(&root), crate::brand::BrandConfig::embedded().unwrap()).await.unwrap();
        let mut inst = instances::create(&core.paths, "HZ", DEFAULT_MINECRAFT, Loader::Horizon, None).await.unwrap();
        let offline = LaunchAuth {
            name: "Steve".into(),
            uuid: "0123456789abcdef0123456789abcdef".into(),
            access_token: "0123456789abcdef0123456789abcdef".into(),
            xuid: "0".into(),
            user_type: "legacy",
        };
        let err = core.prepare_horizon(&mut inst, &offline, &download::no_progress()).await.unwrap_err().to_string();
        assert!(err.contains("Microsoft") && err.contains("offline"), "{err}");
        assert!(!core.paths.horizon_dir().exists(), "không được tải/ghi gì khi bị chặn");
        let _ = std::fs::remove_dir_all(&root);
    }
}
