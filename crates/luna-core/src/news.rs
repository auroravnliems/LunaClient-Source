//! Tin tức + ghi chú phát hành tải từ máy chủ (`brand.newsUrl`, file `news.json` do `scripts/publish-news.ps1` đưa lên),
//! để thêm tin / ghi chú bản mới mà không phải build lại launcher. Lưu đệm vào `<data>/news-cache.json` để mất mạng vẫn có tin.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::{Core, brand::NewsItem, paths::write_atomic};

/// Ghi chú một bản phát hành (nguồn: `release-notes.json` trong repo).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseNote {
    pub version: String,
    /// `YYYY-MM-DD`.
    pub date: String,
    pub title: String,
    #[serde(default)]
    pub items: Vec<String>,
    /// Bản phát hành "im lặng": vẫn tự cập nhật nhưng không lên tab Tin tức / cửa sổ "Có gì mới", thông báo cập nhật
    /// không kèm nội dung. Ghi chú chỉ để lưu trong repo.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub silent: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct News {
    /// Mới nhất trước.
    #[serde(default)]
    pub releases: Vec<ReleaseNote>,
    #[serde(default)]
    pub announcements: Vec<NewsItem>,
}

/// Giới hạn kích thước để file tin lỗi / bị sửa bậy không làm treo giao diện.
fn sanitize(mut n: News) -> News {
    fn cut(s: &mut String, max: usize) {
        if s.chars().count() > max {
            *s = s.chars().take(max).collect();
        }
    }
    // publish-news.ps1 đã bỏ bản im lặng; lọc lại phòng khi news.json cũ / đưa lên tay.
    n.releases.retain(|r| !r.silent);
    n.releases.truncate(30);
    for r in &mut n.releases {
        cut(&mut r.version, 32);
        cut(&mut r.date, 10);
        cut(&mut r.title, 120);
        r.items.truncate(20);
        for i in &mut r.items {
            cut(i, 300);
        }
    }
    n.announcements.truncate(20);
    for a in &mut n.announcements {
        cut(&mut a.title, 120);
        cut(&mut a.date, 10);
        cut(&mut a.body, 1000);
        if a.link.as_deref().is_some_and(|l| !l.starts_with("https://")) {
            a.link = None;
        }
    }
    n
}

impl Core {
    /// Tin mới nhất: tải từ máy chủ (6 giây), lỗi thì dùng bản đệm, chưa có đệm thì dùng tin nhúng trong brands.json.
    pub async fn news(&self) -> News {
        let cache = self.paths.root.join("news-cache.json");
        let url = self.brand.news_url.trim();
        if !url.is_empty() {
            let res = self.http.get(url).timeout(Duration::from_secs(6)).send().await;
            if let Ok(r) = res
                && r.status().is_success()
                && let Ok(bytes) = r.bytes().await
                && let Ok(n) = serde_json::from_slice::<News>(&bytes)
            {
                let n = sanitize(n);
                if let Ok(json) = serde_json::to_vec(&n) {
                    let _ = write_atomic(&cache, &json).await;
                }
                return n;
            }
        }
        if let Ok(bytes) = tokio::fs::read(&cache).await
            && let Ok(n) = serde_json::from_slice::<News>(&bytes)
        {
            return sanitize(n);
        }
        News { releases: Vec::new(), announcements: self.brand.news.clone() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_notes_file_is_valid() {
        let raw = include_str!("../../../release-notes.json");
        let notes: Vec<ReleaseNote> = serde_json::from_str(raw).expect("release-notes.json phải là mảng ghi chú hợp lệ");
        assert!(!notes.is_empty());
        let current = env!("CARGO_PKG_VERSION");
        assert!(
            notes.iter().any(|n| n.version == current),
            "release-notes.json chưa có ghi chú cho bản {current} — thêm trước khi phát hành"
        );
        for n in &notes {
            assert_eq!(n.date.len(), 10, "ngày phải dạng YYYY-MM-DD: {}", n.version);
            assert!(!n.title.trim().is_empty() && !n.items.is_empty(), "ghi chú {} thiếu tiêu đề / nội dung", n.version);
        }
    }

    #[test]
    fn silent_releases_stay_out_of_news() {
        let note = |version: &str, silent: bool| ReleaseNote {
            version: version.into(),
            date: "2026-10-29".into(),
            title: "t".into(),
            items: vec!["i".into()],
            silent,
        };
        let n = sanitize(News {
            releases: vec![note("0.4.1", true), note("0.4.0", false)],
            announcements: vec![],
        });
        assert_eq!(n.releases.len(), 1);
        assert_eq!(n.releases[0].version, "0.4.0");
        // Bản thường không ghi thêm trường "silent" vào news.json.
        assert!(!serde_json::to_string(&note("0.4.0", false)).unwrap().contains("silent"));
    }

    #[test]
    fn sanitize_drops_unsafe_links() {
        let n = sanitize(News {
            releases: vec![],
            announcements: vec![NewsItem {
                title: "x".into(),
                date: "2026-10-22".into(),
                body: "y".into(),
                link: Some("javascript:alert(1)".into()),
            }],
        });
        assert!(n.announcements[0].link.is_none());
    }
}
