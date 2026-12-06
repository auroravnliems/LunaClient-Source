//! Forge và NeoForge: tải installer rồi tự làm phần việc của installer
//! (ghi version JSON, tải thư viện, chạy các "processor" để vá client jar).
//!
//! Hỗ trợ định dạng installer mới (Forge 1.13+ và mọi bản NeoForge) và định dạng cũ
//! (`versionInfo`, Forge 1.12.2 trở về trước) ở mức cơ bản.

use std::{
    collections::HashMap,
    io::Read,
    path::{Path, PathBuf},
    process::Stdio,
};

use serde_json::Value;

use super::LoaderVersion;
use crate::{
    Error, Result,
    download::{self, ProgressFn, Task},
    libraries::MOJANG_LIBRARIES,
    maven::Coord,
    mojang::{self, Library, VersionManifest},
    paths::{Paths, write_atomic},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flavor {
    Forge,
    NeoForge,
}

const FORGE_MAVEN: &str = "https://maven.minecraftforge.net/";
const NEOFORGE_MAVEN: &str = "https://maven.neoforged.net/releases/";

impl Flavor {
    fn installer_url(self, version: &str) -> String {
        match self {
            Flavor::Forge => {
                format!("{FORGE_MAVEN}net/minecraftforge/forge/{version}/forge-{version}-installer.jar")
            }
            Flavor::NeoForge => {
                format!("{NEOFORGE_MAVEN}net/neoforged/neoforge/{version}/neoforge-{version}-installer.jar")
            }
        }
    }
}

/// Tiền tố số phiên bản NeoForge cho một bản Minecraft: `1.21.1` → `21.1.`, `1.21` → `21.0.`, `26.1` → `26.1.`.
pub fn neoforge_prefix(game: &str) -> String {
    match game.strip_prefix("1.") {
        Some(rest) if !rest.contains('.') => format!("{rest}.0."),
        Some(rest) => format!("{rest}."),
        None => format!("{game}."),
    }
}

pub async fn versions(http: &reqwest::Client, flavor: Flavor, game: &str) -> Result<Vec<LoaderVersion>> {
    match flavor {
        Flavor::Forge => {
            let meta: HashMap<String, Vec<String>> = crate::http::get_json(
                http,
                "https://files.minecraftforge.net/net/minecraftforge/forge/maven-metadata.json",
            )
            .await?;
            let promos: Value = crate::http::get_json(
                http,
                "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json",
            )
            .await
            .unwrap_or(Value::Null);
            let recommended = promos["promos"][format!("{game}-recommended")].as_str().map(|v| format!("{game}-{v}"));
            let mut list: Vec<LoaderVersion> = meta
                .get(game)
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .map(|v| LoaderVersion { stable: recommended.as_deref() == Some(v.as_str()), version: v })
                .collect();
            list.reverse();
            // Không có bản "recommended" thì coi bản mới nhất là ổn định.
            if recommended.is_none()
                && let Some(first) = list.first_mut()
            {
                first.stable = true;
            }
            Ok(list)
        }
        Flavor::NeoForge => {
            let meta: Value = crate::http::get_json(
                http,
                "https://maven.neoforged.net/api/maven/versions/releases/net/neoforged/neoforge",
            )
            .await?;
            let prefix = neoforge_prefix(game);
            let mut list: Vec<LoaderVersion> = meta["versions"]
                .as_array()
                .map(|a| a.as_slice())
                .unwrap_or_default()
                .iter()
                .filter_map(Value::as_str)
                .filter(|v| v.starts_with(&prefix))
                .map(|v| LoaderVersion { stable: !v.contains("beta") && !v.contains("alpha"), version: v.to_owned() })
                .collect();
            list.reverse();
            Ok(list)
        }
    }
}

fn read_zip_entry(zip: &mut zip::ZipArchive<std::fs::File>, name: &str) -> Result<Option<Vec<u8>>> {
    let name = name.trim_start_matches('/');
    let mut entry = match zip.by_name(name) {
        Ok(e) => e,
        Err(zip::result::ZipError::FileNotFound) => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let mut buf = Vec::with_capacity(entry.size() as usize);
    entry.read_to_end(&mut buf)?;
    Ok(Some(buf))
}

fn lib_path(paths: &Paths, coord: &str) -> Result<PathBuf> {
    let c = Coord::parse(coord).ok_or_else(|| Error::msg(format!("Toạ độ Maven không hợp lệ: {coord}")))?;
    Ok(paths.libraries_dir().join(c.path()))
}

/// Tải thư viện của installer; thư viện có URL rỗng thì lấy trong thư mục `maven/` của chính installer.
async fn fetch_libraries(
    http: &reqwest::Client,
    paths: &Paths,
    installer: &Path,
    libs: &[Library],
    default_base: &str,
    progress: &ProgressFn,
) -> Result<()> {
    let mut tasks = Vec::new();
    let mut embedded = Vec::new();
    for lib in libs {
        let Some(coord) = Coord::parse(&lib.name) else { continue };
        let artifact = lib.downloads.as_ref().and_then(|d| d.artifact.as_ref());
        let rel = artifact.and_then(|a| a.path.clone()).unwrap_or_else(|| coord.path());
        let path = paths.libraries_dir().join(&rel);
        match artifact {
            Some(a) if !a.url.is_empty() => {
                tasks.push(Task { url: a.url.clone(), path, sha1: a.sha1.clone(), size: a.size })
            }
            Some(_) => embedded.push((format!("maven/{rel}"), path)),
            None => {
                let base = lib.url.as_deref().unwrap_or(default_base);
                let base = if base.ends_with('/') { base.to_owned() } else { format!("{base}/") };
                tasks.push(Task { url: format!("{base}{rel}"), path: path.clone(), sha1: None, size: None });
                embedded.push((format!("maven/{rel}"), path));
            }
        }
    }

    // Lấy file nhúng trước; file nào đã có thì phần tải phía dưới sẽ bỏ qua.
    let installer = installer.to_path_buf();
    tokio::task::spawn_blocking(move || -> Result<()> {
        let mut zip = zip::ZipArchive::new(std::fs::File::open(&installer)?)?;
        for (name, path) in embedded {
            if path.is_file() {
                continue;
            }
            if let Some(bytes) = read_zip_entry(&mut zip, &name)? {
                if let Some(p) = path.parent() {
                    std::fs::create_dir_all(p)?;
                }
                std::fs::write(&path, bytes)?;
            }
        }
        Ok(())
    })
    .await
    .map_err(|e| Error::msg(e.to_string()))??;

    download::download_all(http, tasks, "loader", 8, progress).await
}

fn main_class_of(jar: &Path) -> Result<String> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(jar)?)?;
    let manifest = read_zip_entry(&mut zip, "META-INF/MANIFEST.MF")?
        .ok_or_else(|| Error::msg(format!("{} không có MANIFEST", jar.display())))?;
    String::from_utf8_lossy(&manifest)
        .lines()
        .find_map(|l| l.strip_prefix("Main-Class:").map(|s| s.trim().to_owned()))
        .ok_or_else(|| Error::msg(format!("{} không có Main-Class", jar.display())))
}

/// Thay `{KEY}` và `[maven:coord]` trong tham số processor.
fn substitute(paths: &Paths, arg: &str, data: &HashMap<String, String>) -> Result<String> {
    if let Some(coord) = arg.strip_prefix('[').and_then(|a| a.strip_suffix(']')) {
        return Ok(lib_path(paths, coord)?.to_string_lossy().into_owned());
    }
    let mut out = String::with_capacity(arg.len());
    let mut rest = arg;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        match after.find('}') {
            Some(end) => {
                let key = &after[..end];
                match data.get(key) {
                    Some(v) => out.push_str(v),
                    None => {
                        out.push('{');
                        out.push_str(key);
                        out.push('}');
                    }
                }
                rest = &after[end + 1..];
            }
            None => {
                out.push_str(&rest[start..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
pub async fn install(
    http: &reqwest::Client,
    paths: &Paths,
    manifest: Option<&VersionManifest>,
    flavor: Flavor,
    game: &str,
    loader_version: &str,
    java: &Path,
    progress: &ProgressFn,
) -> Result<String> {
    let installer = paths
        .cache_dir()
        .join("installers")
        .join(format!("{}-{loader_version}-installer.jar", if flavor == Flavor::Forge { "forge" } else { "neoforge" }));
    download::download_one(
        http,
        &Task { url: flavor.installer_url(loader_version), path: installer.clone(), sha1: None, size: None },
    )
    .await
    .map_err(|e| Error::msg(format!("Không tải được installer {loader_version}: {e}")))?;

    let inst = installer.clone();
    let (profile, version_json): (Value, Option<Value>) = tokio::task::spawn_blocking(move || -> Result<_> {
        let mut zip = zip::ZipArchive::new(std::fs::File::open(&inst)?)?;
        let profile: Value = serde_json::from_slice(
            &read_zip_entry(&mut zip, "install_profile.json")?
                .ok_or_else(|| Error::msg("Installer không có install_profile.json"))?,
        )?;
        let vj = match profile["json"].as_str() {
            Some(name) => read_zip_entry(&mut zip, name)?.map(|b| serde_json::from_slice(&b)).transpose()?,
            None => None,
        };
        Ok((profile, vj))
    })
    .await
    .map_err(|e| Error::msg(e.to_string()))??;

    let default_base = if flavor == Flavor::Forge { FORGE_MAVEN } else { NEOFORGE_MAVEN };

    // Installer kiểu cũ (Forge ≤ 1.12.2).
    if let Some(info) = profile.get("versionInfo") {
        return install_legacy(http, paths, &installer, &profile, info, progress).await;
    }

    let version_json = version_json.ok_or_else(|| Error::msg("Installer không có version.json"))?;
    let id = version_json["id"]
        .as_str()
        .or_else(|| profile["version"].as_str())
        .ok_or_else(|| Error::msg("Không xác định được id phiên bản loader"))?
        .to_owned();

    // Processor cần client jar vanilla.
    mojang::ensure_vanilla_json(http, paths, manifest, game).await?;
    let vanilla = mojang::read_version_json(paths, game).await?;
    let client_jar = paths.version_jar(game);
    if let Some(c) = vanilla.downloads.as_ref().and_then(|d| d.client.as_ref()) {
        download::download_one(
            http,
            &Task { url: c.url.clone(), path: client_jar.clone(), sha1: c.sha1.clone(), size: c.size },
        )
        .await?;
    }

    let mut libs: Vec<Library> = serde_json::from_value(profile["libraries"].clone()).unwrap_or_default();
    libs.extend(serde_json::from_value::<Vec<Library>>(version_json["libraries"].clone()).unwrap_or_default());
    fetch_libraries(http, paths, &installer, &libs, default_base, progress).await?;

    // Bảng dữ liệu cho processor.
    let work = paths.cache_dir().join("installers").join(format!("work-{loader_version}"));
    let mut data: HashMap<String, String> = HashMap::new();
    data.insert("SIDE".into(), "client".into());
    data.insert("MINECRAFT_JAR".into(), client_jar.to_string_lossy().into_owned());
    data.insert("MINECRAFT_VERSION".into(), game.to_owned());
    data.insert("ROOT".into(), paths.root.to_string_lossy().into_owned());
    data.insert("INSTALLER".into(), installer.to_string_lossy().into_owned());
    data.insert("LIBRARY_DIR".into(), paths.libraries_dir().to_string_lossy().into_owned());
    let mut to_extract = Vec::new();
    if let Some(map) = profile["data"].as_object() {
        for (key, v) in map {
            let Some(val) = v["client"].as_str() else { continue };
            let resolved = if let Some(coord) = val.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                lib_path(paths, coord)?.to_string_lossy().into_owned()
            } else if let Some(lit) = val.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')) {
                lit.to_owned()
            } else if val.starts_with('/') {
                let target = work.join(val.trim_start_matches('/'));
                to_extract.push((val.to_owned(), target.clone()));
                target.to_string_lossy().into_owned()
            } else {
                val.to_owned()
            };
            data.insert(key.clone(), resolved);
        }
    }
    let inst = installer.clone();
    tokio::task::spawn_blocking(move || -> Result<()> {
        let mut zip = zip::ZipArchive::new(std::fs::File::open(&inst)?)?;
        for (name, target) in to_extract {
            if let Some(bytes) = read_zip_entry(&mut zip, &name)? {
                if let Some(p) = target.parent() {
                    std::fs::create_dir_all(p)?;
                }
                std::fs::write(&target, bytes)?;
            }
        }
        Ok(())
    })
    .await
    .map_err(|e| Error::msg(e.to_string()))??;

    let processors: Vec<Value> = profile["processors"].as_array().cloned().unwrap_or_default();
    let client_procs: Vec<&Value> =
        processors.iter().filter(|p| p["sides"].as_array().is_none_or(|s| s.iter().any(|x| x == "client"))).collect();
    let total = client_procs.len() as u64;
    for (i, proc) in client_procs.into_iter().enumerate() {
        download::report(progress, "processors", i as u64, total);
        run_processor(paths, proc, &data, java).await?;
    }
    download::report(progress, "processors", total, total);

    write_atomic(&paths.version_json(&id), &serde_json::to_vec_pretty(&version_json)?).await?;
    let _ = tokio::fs::remove_dir_all(&work).await;
    Ok(id)
}

async fn outputs_ok(paths: &Paths, proc: &Value, data: &HashMap<String, String>) -> bool {
    let Some(outputs) = proc["outputs"].as_object() else { return false };
    if outputs.is_empty() {
        return false;
    }
    for (file, sha) in outputs {
        let (Ok(file), Some(sha)) = (substitute(paths, file, data), sha.as_str()) else { return false };
        let Ok(expected) = substitute(paths, sha, data) else { return false };
        let expected = expected.trim_matches('\'');
        match download::file_sha1(Path::new(&file)).await {
            Ok(h) if h.eq_ignore_ascii_case(expected) => {}
            _ => return false,
        }
    }
    true
}

async fn run_processor(paths: &Paths, proc: &Value, data: &HashMap<String, String>, java: &Path) -> Result<()> {
    if outputs_ok(paths, proc, data).await {
        return Ok(());
    }
    let jar_coord = proc["jar"].as_str().ok_or_else(|| Error::msg("Processor thiếu jar"))?;
    let jar = lib_path(paths, jar_coord)?;
    let jar2 = jar.clone();
    let main_class =
        tokio::task::spawn_blocking(move || main_class_of(&jar2)).await.map_err(|e| Error::msg(e.to_string()))??;

    let sep = if cfg!(windows) { ";" } else { ":" };
    let mut cp = vec![jar.to_string_lossy().into_owned()];
    for c in proc["classpath"].as_array().map(|a| a.as_slice()).unwrap_or_default() {
        if let Some(c) = c.as_str() {
            cp.push(lib_path(paths, c)?.to_string_lossy().into_owned());
        }
    }
    let mut args = Vec::new();
    for a in proc["args"].as_array().map(|a| a.as_slice()).unwrap_or_default() {
        if let Some(a) = a.as_str() {
            args.push(substitute(paths, a, data)?);
        }
    }

    let mut cmd = tokio::process::Command::new(java);
    cmd.arg("-cp").arg(cp.join(sep)).arg(&main_class).args(&args);
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    let out = cmd.output().await.map_err(|e| Error::msg(format!("Không chạy được Java cho processor: {e}")))?;
    if !out.status.success() {
        let text = String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout);
        let tail: Vec<&str> = text.lines().rev().take(15).collect();
        let tail: Vec<&str> = tail.into_iter().rev().collect();
        return Err(Error::msg(format!(
            "Processor {main_class} lỗi (mã {:?}):\n{}",
            out.status.code(),
            tail.join("\n")
        )));
    }
    Ok(())
}

/// Installer kiểu cũ: `versionInfo` chính là version JSON, jar "universal" nằm sẵn trong installer.
async fn install_legacy(
    http: &reqwest::Client,
    paths: &Paths,
    installer: &Path,
    profile: &Value,
    info: &Value,
    progress: &ProgressFn,
) -> Result<String> {
    let id = info["id"]
        .as_str()
        .or_else(|| profile["install"]["target"].as_str())
        .ok_or_else(|| Error::msg("Installer cũ không có id phiên bản"))?
        .to_owned();
    let universal_name = profile["install"]["filePath"].as_str().map(str::to_owned);
    let universal_coord = profile["install"]["path"].as_str().map(str::to_owned);
    if let (Some(name), Some(coord)) = (universal_name, universal_coord) {
        let target = lib_path(paths, &coord)?;
        let inst = installer.to_path_buf();
        tokio::task::spawn_blocking(move || -> Result<()> {
            let mut zip = zip::ZipArchive::new(std::fs::File::open(&inst)?)?;
            let bytes =
                read_zip_entry(&mut zip, &name)?.ok_or_else(|| Error::msg("Installer cũ thiếu jar universal"))?;
            if let Some(p) = target.parent() {
                std::fs::create_dir_all(p)?;
            }
            std::fs::write(&target, bytes)?;
            Ok(())
        })
        .await
        .map_err(|e| Error::msg(e.to_string()))??;
    }

    // Thư viện kiểu cũ chỉ có `name` + `url` (thường là maven Forge), không có checksum dùng được.
    let mut cleaned = info.clone();
    if let Some(libs) = cleaned["libraries"].as_array_mut() {
        libs.retain(|l| l["clientreq"].as_bool().unwrap_or(true) || l.get("serverreq").is_none());
        for l in libs.iter_mut() {
            if let Some(obj) = l.as_object_mut() {
                obj.remove("checksums");
                if obj.get("url").and_then(Value::as_str).is_some_and(|u| u.contains("files.minecraftforge.net")) {
                    obj.insert("url".into(), Value::String(FORGE_MAVEN.into()));
                }
            }
        }
    }
    let libs: Vec<Library> = serde_json::from_value(cleaned["libraries"].clone()).unwrap_or_default();
    fetch_libraries(http, paths, installer, &libs, MOJANG_LIBRARIES, progress).await?;
    write_atomic(&paths.version_json(&id), &serde_json::to_vec_pretty(&cleaned)?).await?;
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neoforge_prefixes() {
        assert_eq!(neoforge_prefix("1.21.1"), "21.1.");
        assert_eq!(neoforge_prefix("1.21"), "21.0.");
        assert_eq!(neoforge_prefix("26.1"), "26.1.");
    }

    #[test]
    fn substitutes_keys() {
        let paths = Paths::new("C:/x");
        let mut data = HashMap::new();
        data.insert("SIDE".to_string(), "client".to_string());
        assert_eq!(substitute(&paths, "--side={SIDE}", &data).unwrap(), "--side=client");
        assert_eq!(substitute(&paths, "{UNKNOWN}", &data).unwrap(), "{UNKNOWN}");
    }
}
