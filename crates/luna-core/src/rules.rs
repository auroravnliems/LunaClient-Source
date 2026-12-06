//! Đánh giá `rules` trong file version JSON của Mojang (theo hệ điều hành và tính năng).

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Rule {
    pub action: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub os: Option<OsRule>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub features: Option<HashMap<String, bool>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct OsRule {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arch: Option<String>,
}

/// Các tính năng bật khi chạy game (ảnh hưởng tham số được thêm vào).
#[derive(Debug, Clone, Default)]
pub struct Features {
    pub custom_resolution: bool,
    pub quick_play_multiplayer: bool,
}

impl Features {
    fn get(&self, name: &str) -> bool {
        match name {
            "has_custom_resolution" => self.custom_resolution,
            "is_quick_play_multiplayer" => self.quick_play_multiplayer,
            // Không bao giờ chạy bản demo; quick play singleplayer/realms chưa dùng.
            _ => false,
        }
    }
}

/// Tên hệ điều hành theo cách Mojang gọi.
pub fn os_name() -> &'static str {
    match std::env::consts::OS {
        "windows" => "windows",
        "macos" => "osx",
        _ => "linux",
    }
}

fn os_matches(os: &OsRule) -> bool {
    if let Some(name) = &os.name
        && name != os_name()
    {
        return false;
    }
    if let Some(arch) = &os.arch {
        let ours = match std::env::consts::ARCH {
            "x86" => "x86",
            "aarch64" => "arm64",
            _ => "x86_64",
        };
        if arch != ours && !(arch == "x64" && ours == "x86_64") {
            return false;
        }
    }
    true
}

/// Không có rule thì cho phép; có rule thì rule khớp cuối cùng quyết định.
pub fn allowed(rules: &[Rule], features: &Features) -> bool {
    if rules.is_empty() {
        return true;
    }
    let mut result = false;
    for rule in rules {
        let os_ok = rule.os.as_ref().is_none_or(os_matches);
        let feat_ok = rule.features.as_ref().is_none_or(|f| f.iter().all(|(k, v)| features.get(k) == *v));
        if os_ok && feat_ok {
            result = rule.action == "allow";
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disallow_other_os() {
        let rules = vec![
            Rule { action: "allow".into(), ..Default::default() },
            Rule {
                action: "disallow".into(),
                os: Some(OsRule { name: Some("nonexistent-os".into()), arch: None }),
                features: None,
            },
        ];
        assert!(allowed(&rules, &Features::default()));
    }

    #[test]
    fn feature_rule_needs_feature() {
        let mut f = HashMap::new();
        f.insert("has_custom_resolution".to_string(), true);
        let rules = vec![Rule { action: "allow".into(), os: None, features: Some(f) }];
        assert!(!allowed(&rules, &Features::default()));
        assert!(allowed(&rules, &Features { custom_resolution: true, ..Default::default() }));
    }
}
