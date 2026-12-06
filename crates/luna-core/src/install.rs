//! Chuẩn bị đủ mọi thứ để chạy một instance: phiên bản, loader, thư viện, asset, Java, natives.

use std::path::PathBuf;

use crate::{
    Core, Error, Result,
    assets::{self, PreparedAssets},
    download::{self, ProgressFn, Task},
    instances::{self, Instance, Loader},
    java, libraries, loaders,
    loaders::{fabric, forge},
    mojang::{self, VersionJson},
};

#[derive(Debug)]
pub struct Prepared {
    pub version: VersionJson,
    pub java: PathBuf,
    pub classpath: Vec<PathBuf>,
    pub client_jar: PathBuf,
    pub natives_dir: PathBuf,
    pub assets: PreparedAssets,
    pub game_dir: PathBuf,
    /// Tham số log4j đã điền đường dẫn file cấu hình.
    pub logging_arg: Option<String>,
}

impl Core {
    async fn java_for(&self, inst: &Instance, component: &str, progress: &ProgressFn) -> Result<PathBuf> {
        let custom = match &inst.java_path {
            Some(p) if !p.trim().is_empty() => Some(p.clone()),
            _ => self.settings.read().await.java_path.clone().filter(|p| !p.trim().is_empty()),
        };
        if let Some(p) = custom {
            let p = PathBuf::from(p);
            if !p.is_file() {
                return Err(Error::msg(format!("Không tìm thấy Java đã chọn: {}", p.display())));
            }
            return Ok(p);
        }
        java::ensure_runtime(&self.http, &self.paths, component, progress).await
    }

    /// Cài loader nếu instance chưa có version JSON của loader; trả về id phiên bản để chạy.
    async fn ensure_loader(
        &self,
        inst: &mut Instance,
        manifest: Option<&mojang::VersionManifest>,
        java: &std::path::Path,
        progress: &ProgressFn,
    ) -> Result<String> {
        if matches!(inst.loader, Loader::Vanilla | Loader::Horizon) {
            return Ok(inst.game_version.clone());
        }
        if let Some(id) = &inst.version_id
            && tokio::fs::metadata(self.paths.version_json(id)).await.is_ok()
        {
            return Ok(id.clone());
        }
        download::report(progress, "loader", 0, 1);
        let loader_version = match &inst.loader_version {
            Some(v) => v.clone(),
            None => loaders::pick_default(&loaders::versions(&self.http, inst.loader, &inst.game_version).await?)
                .ok_or_else(|| {
                    Error::msg(format!("{} chưa hỗ trợ Minecraft {}", inst.loader.label(), inst.game_version))
                })?,
        };
        let game = inst.game_version.clone();
        let id = match inst.loader {
            Loader::Fabric => {
                fabric::install(&self.http, &self.paths, fabric::Flavor::Fabric, &game, &loader_version).await?
            }
            Loader::Quilt => {
                fabric::install(&self.http, &self.paths, fabric::Flavor::Quilt, &game, &loader_version).await?
            }
            Loader::Forge | Loader::NeoForge => {
                let flavor = if inst.loader == Loader::Forge { forge::Flavor::Forge } else { forge::Flavor::NeoForge };
                forge::install(&self.http, &self.paths, manifest, flavor, &game, &loader_version, java, progress)
                    .await?
            }
            Loader::Vanilla | Loader::Horizon => unreachable!(),
        };
        inst.loader_version = Some(loader_version);
        inst.version_id = Some(id.clone());
        instances::save(&self.paths, inst).await?;
        download::report(progress, "loader", 1, 1);
        Ok(id)
    }

    pub async fn prepare_instance(&self, inst: &mut Instance, progress: &ProgressFn) -> Result<Prepared> {
        if inst.loader == Loader::Horizon {
            return Err(Error::msg("Instance Horizon không chạy bằng Java: dùng Core::prepare_horizon"));
        }
        download::report(progress, "version", 0, 1);
        let manifest = match self.version_manifest().await {
            Ok(m) => Some(m),
            Err(e) => {
                log::warn!("Đang chạy không có danh sách phiên bản: {e}");
                None
            }
        };
        mojang::ensure_vanilla_json(&self.http, &self.paths, manifest.as_ref(), &inst.game_version).await?;
        let vanilla = mojang::read_version_json(&self.paths, &inst.game_version).await?;
        let component = vanilla
            .java_version
            .as_ref()
            .map(|j| j.component.clone())
            .unwrap_or_else(|| java::LEGACY_COMPONENT.to_owned());
        let java = self.java_for(inst, &component, progress).await?;

        let version_id = self.ensure_loader(inst, manifest.as_ref(), &java, progress).await?;
        let version = mojang::resolve_version(&self.http, &self.paths, manifest.as_ref(), &version_id).await?;
        download::report(progress, "version", 1, 1);

        let jar_id = version.jar_id.clone().unwrap_or_else(|| version.id.clone());
        let client_jar = self.paths.version_jar(&jar_id);
        let libs = libraries::resolve(&self.paths, &version);
        let mut tasks = libs.tasks;
        if let Some(c) = version.downloads.as_ref().and_then(|d| d.client.as_ref()) {
            tasks.push(Task { url: c.url.clone(), path: client_jar.clone(), sha1: c.sha1.clone(), size: c.size });
        }
        let mut logging_arg = None;
        if let Some(client) = version.logging.as_ref().and_then(|l| l.get("client"))
            && let (Some(arg), Some(file)) = (client["argument"].as_str(), client.get("file"))
            && let (Some(id), Some(url)) = (file["id"].as_str(), file["url"].as_str())
        {
            let path = self.paths.assets_dir().join("log_configs").join(id);
            tasks.push(Task {
                url: url.to_owned(),
                path: path.clone(),
                sha1: file["sha1"].as_str().map(str::to_owned),
                size: file["size"].as_u64(),
            });
            logging_arg = Some(arg.replace("${path}", &path.to_string_lossy()));
        }
        download::download_all(&self.http, tasks, "libraries", download::DEFAULT_CONCURRENCY, progress).await?;
        if !client_jar.is_file() {
            return Err(Error::msg(format!("Thiếu file game {}", client_jar.display())));
        }

        let game_dir = self.paths.game_dir(&inst.id);
        tokio::fs::create_dir_all(&game_dir).await?;
        let assets = assets::prepare(&self.http, &self.paths, &version, &game_dir, progress).await?;

        let natives_dir = self.paths.natives_dir(&version.id);
        libraries::extract_natives(libs.natives, natives_dir.clone()).await?;
        tokio::fs::create_dir_all(&natives_dir).await?;

        // Giống launcher chính thức: bản loader dùng jar mang tên chính nó (chép từ bản vanilla).
        // Forge/NeoForge 1.17+ dựa vào tên này trong `-DignoreList=…${version_name}.jar`.
        let client_jar = if version.id != jar_id {
            let own = self.paths.version_jar(&version.id);
            let src_len = tokio::fs::metadata(&client_jar).await?.len();
            if !tokio::fs::metadata(&own).await.is_ok_and(|m| m.len() == src_len) {
                tokio::fs::create_dir_all(self.paths.version_dir(&version.id)).await?;
                tokio::fs::copy(&client_jar, &own).await?;
            }
            own
        } else {
            client_jar
        };

        let mut classpath = libs.classpath;
        classpath.push(client_jar.clone());
        Ok(Prepared { version, java, classpath, client_jar, natives_dir, assets, game_dir, logging_arg })
    }
}
