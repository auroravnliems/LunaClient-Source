//! Tính classpath, danh sách file cần tải và giải nén natives từ thư viện của một phiên bản.

use std::path::{Path, PathBuf};

use crate::{
    Result,
    download::Task,
    maven::Coord,
    mojang::{Library, VersionJson},
    paths::Paths,
    rules::{self, Features},
};

pub const MOJANG_LIBRARIES: &str = "https://libraries.minecraft.net/";

#[derive(Debug, Default)]
pub struct ResolvedLibraries {
    pub classpath: Vec<PathBuf>,
    /// Jar chứa natives kiểu cũ cần giải nén, kèm tiền tố bị loại trừ.
    pub natives: Vec<(PathBuf, Vec<String>)>,
    pub tasks: Vec<Task>,
}

fn arch_bits() -> &'static str {
    if cfg!(target_pointer_width = "64") { "64" } else { "32" }
}

fn maven_task(paths: &Paths, lib: &Library, coord: &Coord) -> (PathBuf, Option<Task>) {
    let rel = coord.path();
    let path = paths.libraries_dir().join(&rel);
    let base = lib.url.as_deref().unwrap_or(MOJANG_LIBRARIES);
    let base = if base.ends_with('/') { base.to_owned() } else { format!("{base}/") };
    let task = Task { url: format!("{base}{rel}"), path: path.clone(), sha1: lib.sha1.clone(), size: lib.size };
    (path, Some(task))
}

fn artifact_task(paths: &Paths, coord: Option<&Coord>, a: &crate::mojang::Artifact) -> (PathBuf, Option<Task>) {
    let rel = a.path.clone().or_else(|| coord.map(Coord::path)).unwrap_or_default();
    let path = paths.libraries_dir().join(rel);
    // URL rỗng: thư viện do installer (Forge/NeoForge) tự sinh ra, không tải được.
    let task = (!a.url.is_empty()).then(|| Task {
        url: a.url.clone(),
        path: path.clone(),
        sha1: a.sha1.clone(),
        size: a.size,
    });
    (path, task)
}

pub fn resolve(paths: &Paths, version: &VersionJson) -> ResolvedLibraries {
    let features = Features::default();
    let mut out = ResolvedLibraries::default();
    for lib in &version.libraries {
        if !rules::allowed(lib.rules.as_deref().unwrap_or(&[]), &features) {
            continue;
        }
        let coord = Coord::parse(&lib.name);

        if let Some(natives) = &lib.natives {
            let Some(classifier) = natives.get(rules::os_name()) else { continue };
            let classifier = classifier.replace("${arch}", arch_bits());
            let artifact = lib.downloads.as_ref().and_then(|d| d.classifiers.as_ref()).and_then(|c| c.get(&classifier));
            let (path, task) = match (artifact, &coord) {
                (Some(a), _) => artifact_task(paths, coord.as_ref(), a),
                (None, Some(c)) => {
                    let c = Coord { classifier: Some(classifier.clone()), ..c.clone() };
                    maven_task(paths, lib, &c)
                }
                (None, None) => continue,
            };
            out.tasks.extend(task);
            let exclude = lib.extract.as_ref().map(|e| e.exclude.clone()).unwrap_or_default();
            out.natives.push((path, exclude));
            // Một số thư viện có cả artifact thường lẫn natives.
            if let Some(a) = lib.downloads.as_ref().and_then(|d| d.artifact.as_ref()) {
                let (path, task) = artifact_task(paths, coord.as_ref(), a);
                out.tasks.extend(task);
                out.classpath.push(path);
            }
            continue;
        }

        let (path, task) = match (lib.downloads.as_ref().and_then(|d| d.artifact.as_ref()), &coord) {
            (Some(a), _) => artifact_task(paths, coord.as_ref(), a),
            (None, Some(c)) => maven_task(paths, lib, c),
            (None, None) => continue,
        };
        out.tasks.extend(task);
        if !out.classpath.contains(&path) {
            out.classpath.push(path);
        }
    }
    out
}

/// Giải nén DLL/SO của thư viện natives kiểu cũ (LWJGL 2, bản trước 1.19).
pub async fn extract_natives(natives: Vec<(PathBuf, Vec<String>)>, dest: PathBuf) -> Result<()> {
    if natives.is_empty() {
        return Ok(());
    }
    tokio::task::spawn_blocking(move || -> Result<()> {
        std::fs::create_dir_all(&dest)?;
        for (jar, exclude) in natives {
            extract_one(&jar, &exclude, &dest)?;
        }
        Ok(())
    })
    .await
    .map_err(|e| crate::Error::msg(format!("Lỗi giải nén natives: {e}")))?
}

fn extract_one(jar: &Path, exclude: &[String], dest: &Path) -> Result<()> {
    let file = std::fs::File::open(jar)?;
    let mut zip = zip::ZipArchive::new(file)?;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i)?;
        if entry.is_dir() {
            continue;
        }
        let Some(name) = entry.enclosed_name() else { continue };
        let name_str = name.to_string_lossy().replace('\\', "/");
        if name_str.starts_with("META-INF/") || exclude.iter().any(|e| name_str.starts_with(e.as_str())) {
            continue;
        }
        let out_path = dest.join(&name);
        if std::fs::metadata(&out_path).is_ok_and(|m| m.len() == entry.size()) {
            continue;
        }
        if let Some(p) = out_path.parent() {
            std::fs::create_dir_all(p)?;
        }
        let mut out = std::fs::File::create(&out_path)?;
        std::io::copy(&mut entry, &mut out)?;
    }
    Ok(())
}
