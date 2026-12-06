//! Tải file song song, có kiểm tra SHA-1, thử lại và báo tiến độ.

use std::{
    collections::HashSet,
    ffi::OsString,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use futures::{StreamExt, stream};
use serde::Serialize;
use sha1::{Digest, Sha1};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::{Error, Result};

/// Số file tải cùng lúc. Asset Minecraft gồm hàng nghìn file nhỏ nên cần song song nhiều.
pub const DEFAULT_CONCURRENCY: usize = 24;

#[derive(Debug, Clone)]
pub struct Task {
    pub url: String,
    pub path: PathBuf,
    pub sha1: Option<String>,
    pub size: Option<u64>,
}

/// Tiến độ gửi lên giao diện. `stage` là khoá giai đoạn (ví dụ `libraries`, `assets`, `java`).
#[derive(Debug, Clone, Serialize)]
pub struct Progress {
    pub stage: String,
    pub done: u64,
    pub total: u64,
    /// Dòng mô tả thêm (vd. thông điệp của `horizon-prepare`); đa số giai đoạn không có.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

pub type ProgressFn = Arc<dyn Fn(Progress) + Send + Sync>;

pub fn no_progress() -> ProgressFn {
    Arc::new(|_| {})
}

pub fn report(progress: &ProgressFn, stage: &str, done: u64, total: u64) {
    progress(Progress { stage: stage.to_owned(), done, total, detail: None });
}

/// File đã có và đúng kích thước thì bỏ qua (giống launcher chính thức, tránh băm lại hàng nghìn file mỗi lần chạy).
async fn needs_download(t: &Task) -> bool {
    match tokio::fs::metadata(&t.path).await {
        Ok(m) => t.size.is_some_and(|s| m.len() != s),
        Err(_) => true,
    }
}

pub async fn file_sha1(path: &Path) -> Result<String> {
    let mut file = tokio::fs::File::open(path).await?;
    let mut hasher = Sha1::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

fn part_path(path: &Path) -> PathBuf {
    let mut s: OsString = path.as_os_str().to_owned();
    s.push(".part");
    PathBuf::from(s)
}

async fn try_download(http: &reqwest::Client, t: &Task) -> Result<()> {
    if let Some(parent) = t.path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let part = part_path(&t.path);
    let res = http.get(&t.url).send().await?.error_for_status()?;
    let mut file = tokio::fs::File::create(&part).await?;
    let mut hasher = Sha1::new();
    let mut body = res.bytes_stream();
    while let Some(chunk) = body.next().await {
        let chunk = chunk?;
        hasher.update(&chunk);
        file.write_all(&chunk).await?;
    }
    file.flush().await?;
    drop(file);
    if let Some(expected) = &t.sha1 {
        let got = hex::encode(hasher.finalize());
        if !got.eq_ignore_ascii_case(expected) {
            let _ = tokio::fs::remove_file(&part).await;
            return Err(Error::Checksum(t.url.clone()));
        }
    }
    tokio::fs::rename(&part, &t.path).await?;
    Ok(())
}

/// Tải một file, thử lại tối đa 3 lần.
pub async fn download_one(http: &reqwest::Client, t: &Task) -> Result<()> {
    let mut last = None;
    for attempt in 1..=3u64 {
        match try_download(http, t).await {
            Ok(()) => return Ok(()),
            Err(e) => {
                log::warn!("Tải {} thất bại (lần {attempt}): {e}", t.url);
                last = Some(e);
                tokio::time::sleep(Duration::from_millis(400 * attempt)).await;
            }
        }
    }
    Err(last.unwrap_or_else(|| Error::msg("Không rõ lỗi khi tải file")))
}

/// Tải cả danh sách. Chỉ báo lỗi sau khi đã thử hết, để một file hỏng không chặn các file còn lại.
pub async fn download_all(
    http: &reqwest::Client,
    tasks: Vec<Task>,
    stage: &str,
    concurrency: usize,
    progress: &ProgressFn,
) -> Result<()> {
    let mut seen = HashSet::new();
    let mut pending = Vec::new();
    for t in tasks {
        if seen.insert(t.path.clone()) && needs_download(&t).await {
            pending.push(t);
        }
    }
    let total = pending.len() as u64;
    report(progress, stage, 0, total);
    if total == 0 {
        return Ok(());
    }

    // Mỗi future tự sở hữu dữ liệu (không mượn) để future tổng vẫn `Send` khi chạy trong lệnh Tauri.
    let done = Arc::new(AtomicU64::new(0));
    let step = (total / 100).max(1);
    let jobs = pending.into_iter().map(|t| {
        let http = http.clone();
        let done = done.clone();
        let progress = progress.clone();
        let stage = stage.to_owned();
        async move {
            let r = download_one(&http, &t).await;
            let d = done.fetch_add(1, Ordering::Relaxed) + 1;
            if d.is_multiple_of(step) || d == total {
                report(&progress, &stage, d, total);
            }
            r
        }
    });
    let results: Vec<Result<()>> = stream::iter(jobs).buffer_unordered(concurrency.max(1)).collect().await;

    let mut errors = results.into_iter().filter_map(|r| r.err());
    if let Some(first) = errors.next() {
        let rest = errors.count();
        return Err(Error::msg(if rest == 0 {
            first.to_string()
        } else {
            format!("Không tải được {} file. Lỗi đầu tiên: {first}", rest + 1)
        }));
    }
    Ok(())
}
