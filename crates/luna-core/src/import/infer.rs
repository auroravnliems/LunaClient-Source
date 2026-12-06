//! Suy ra bản Minecraft + loader khi launcher nguồn không ghi rõ.
//!
//! Hai nguồn thông tin:
//! 1. Tên phiên bản / thư mục (`fabric-loader-0.16.10-1.21.4`, `1.20.1-forge-47.3.0`, `neoforge-21.1.77`, `Fabric 1.21.4`…)
//!    và file `versions/<id>/<id>.json` (`inheritsFrom` + thư viện loader).
//! 2. Chính các jar mod: `fabric.mod.json`, `quilt.mod.json`, `META-INF/neoforge.mods.toml`, `META-INF/mods.toml`,
//!    `mcmod.info` — đọc loader và điều kiện phiên bản Minecraft mà mod khai báo, rồi chọn bản được nhiều mod chấp nhận nhất.

use std::{cmp::Ordering, collections::HashMap, io::Read, path::Path};

use crate::instances::Loader;

pub(super) type Ver = Vec<u32>;

/// Đọc số phiên bản ở đầu chuỗi: `1.21.4` → `[1, 21, 4]`, `1.21.4-beta` → `[1, 21, 4]`.
pub(super) fn parse_ver(s: &str) -> Option<Ver> {
    let s = s.trim().trim_start_matches(['v', '=']);
    let end = s.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(s.len());
    let core = s[..end].trim_end_matches('.');
    if core.is_empty() {
        return None;
    }
    core.split('.').map(|p| p.parse::<u32>().ok()).collect()
}

fn cmp_ver(a: &[u32], b: &[u32]) -> Ordering {
    for i in 0..a.len().max(b.len()) {
        let o = a.get(i).copied().unwrap_or(0).cmp(&b.get(i).copied().unwrap_or(0));
        if o != Ordering::Equal {
            return o;
        }
    }
    Ordering::Equal
}

fn ver_string(v: &[u32]) -> String {
    v.iter().map(u32::to_string).collect::<Vec<_>>().join(".")
}

/// `1.21.4`, `1.20`, `26.1.2` (cách đánh số theo năm của Mojang từ 2026). Snapshot (`24w14a`) không tính.
fn is_mc_ver(v: &[u32]) -> bool {
    (2..=3).contains(&v.len()) && ((v[0] == 1 && (2..=30).contains(&v[1])) || (26..=40).contains(&v[0]))
}

pub(super) fn is_mc_version(s: &str) -> bool {
    let s = s.trim();
    !s.is_empty() && s.chars().all(|c| c.is_ascii_digit() || c == '.') && parse_ver(s).is_some_and(|v| is_mc_ver(&v))
}

// ------------------------------------------------------------------ tên phiên bản

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct VersionHint {
    pub mc: Option<String>,
    pub loader: Option<Loader>,
}

/// Tên loader trong chuỗi bất kỳ (`Fabric 1.21.4`, `neoforge-21.1.77`, `net.fabricmc.fabric-loader`…).
pub(super) fn loader_in(text: &str) -> Option<Loader> {
    let t = text.to_ascii_lowercase();
    if t.contains("neoforge") || t.contains("neoforged") {
        Some(Loader::NeoForge)
    } else if t.contains("forge") {
        Some(Loader::Forge)
    } else if t.contains("quilt") {
        Some(Loader::Quilt)
    } else if t.contains("fabric") {
        Some(Loader::Fabric)
    } else {
        None
    }
}

/// Phân tích id phiên bản / tên thư mục. Không đọc file nào.
pub(super) fn parse_version_id(id: &str) -> VersionHint {
    let loader = loader_in(id);
    let lower = id.to_ascii_lowercase();
    // Mỗi token bỏ chữ cái đứng đầu: "forge1.12.2" → "1.12.2".
    let tokens: Vec<Ver> = lower
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '.'))
        .map(|t| t.trim_start_matches(|c: char| c.is_ascii_alphabetic()))
        .filter(|t| !t.is_empty() && t.chars().all(|c| c.is_ascii_digit() || c == '.'))
        .filter_map(parse_ver)
        .collect();
    // Bản 1.x đứng sau cùng (fabric-loader-0.16.10-1.21.4) hoặc đứng đầu (1.20.1-forge-47.3.0): lấy token cuối khớp.
    let mut mc = tokens.iter().rev().find(|v| is_mc_ver(v) && v[0] == 1).map(|v| ver_string(v));
    if mc.is_none() && loader != Some(Loader::NeoForge) {
        mc = tokens.iter().find(|v| is_mc_ver(v) && v[0] >= 26).map(|v| ver_string(v));
    }
    // NeoForge đánh số theo MC: 21.1.77 → 1.21.1, 20.4.x → 1.20.4, 21.0.x → 1.21.
    if mc.is_none() && loader == Some(Loader::NeoForge) {
        mc = tokens
            .iter()
            .find(|v| v.len() >= 2 && (18..=25).contains(&v[0]))
            .map(|v| if v[1] == 0 { format!("1.{}", v[0]) } else { format!("1.{}.{}", v[0], v[1]) });
    }
    VersionHint { mc, loader }
}

/// Id phiên bản an toàn để ghép đường dẫn (id lấy từ file người khác).
fn safe_component(id: &str) -> bool {
    !id.is_empty() && !id.contains(['/', '\\']) && id != ".." && id != "."
}

/// Phân tích id + (nếu có) `versions/<id>/<id>.json` trong thư mục `.minecraft`-kiểu `root`.
pub(super) fn from_version_id(root: &Path, id: &str) -> VersionHint {
    let mut hint = parse_version_id(id);
    if !safe_component(id) {
        return hint;
    }
    let file = root.join("versions").join(id).join(format!("{id}.json"));
    let Some(v) = read_json(&file) else { return hint };
    if let Some(inh) = v.get("inheritsFrom").and_then(|x| x.as_str()).filter(|s| !s.is_empty()) {
        hint.mc = Some(inh.to_owned());
    } else if hint.mc.is_none() && is_mc_version(id) {
        hint.mc = Some(id.to_owned());
    }
    if let Some(libs) = v.get("libraries").and_then(|x| x.as_array()) {
        let names: Vec<&str> = libs.iter().filter_map(|l| l.get("name").and_then(|n| n.as_str())).collect();
        let has = |p: &str| names.iter().any(|n| n.starts_with(p));
        let found =
            if has("net.neoforged:neoforge") || has("net.neoforged.fancymodloader") || has("net.neoforged:forge") {
                Some(Loader::NeoForge)
            } else if has("net.fabricmc:fabric-loader") {
                Some(Loader::Fabric)
            } else if has("org.quiltmc:quilt-loader") {
                Some(Loader::Quilt)
            } else if has("net.minecraftforge:forge")
                || has("net.minecraftforge:fmlloader")
                || has("net.minecraftforge:minecraftforge")
                || has("cpw.mods:modlauncher")
            {
                Some(Loader::Forge)
            } else {
                None
            };
        if found.is_some() {
            hint.loader = found;
        }
    }
    hint
}

/// Đọc JSON nhỏ (cấu hình launcher); file quá lớn hoặc hỏng thì bỏ qua.
pub(super) fn read_json(path: &Path) -> Option<serde_json::Value> {
    let md = std::fs::metadata(path).ok()?;
    if !md.is_file() || md.len() > 64 * 1024 * 1024 {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
    serde_json::from_slice(bytes).ok()
}

// ------------------------------------------------------------------ điều kiện phiên bản của mod

/// Khoảng phiên bản; thiếu cận nghĩa là không giới hạn phía đó. `(số, có tính chính nó)`.
#[derive(Debug, Clone, Default)]
pub(super) struct Interval {
    lo: Option<(Ver, bool)>,
    hi: Option<(Ver, bool)>,
}

impl Interval {
    fn tighten_lo(&mut self, v: Ver, inclusive: bool) {
        let better = match &self.lo {
            None => true,
            Some((cur, ci)) => match cmp_ver(&v, cur) {
                Ordering::Greater => true,
                Ordering::Equal => *ci && !inclusive,
                Ordering::Less => false,
            },
        };
        if better {
            self.lo = Some((v, inclusive));
        }
    }

    fn tighten_hi(&mut self, v: Ver, inclusive: bool) {
        let better = match &self.hi {
            None => true,
            Some((cur, ci)) => match cmp_ver(&v, cur) {
                Ordering::Less => true,
                Ordering::Equal => *ci && !inclusive,
                Ordering::Greater => false,
            },
        };
        if better {
            self.hi = Some((v, inclusive));
        }
    }

    fn accepts(&self, v: &[u32]) -> bool {
        let lo_ok = self.lo.as_ref().is_none_or(|(l, incl)| match cmp_ver(v, l) {
            Ordering::Greater => true,
            Ordering::Equal => *incl,
            Ordering::Less => false,
        });
        let hi_ok = self.hi.as_ref().is_none_or(|(h, incl)| match cmp_ver(v, h) {
            Ordering::Less => true,
            Ordering::Equal => *incl,
            Ordering::Greater => false,
        });
        lo_ok && hi_ok
    }
}

/// Hợp (OR) của các khoảng.
#[derive(Debug, Clone, Default)]
pub(super) struct Pred(Vec<Interval>);

impl Pred {
    pub(super) fn accepts(&self, v: &[u32]) -> bool {
        self.0.iter().any(|i| i.accepts(v))
    }
}

/// Tăng thành phần cuối: `[1, 20]` → `[1, 21]`.
fn bump_last(v: &[u32]) -> Ver {
    let mut o = v.to_vec();
    if let Some(l) = o.last_mut() {
        *l += 1;
    }
    o
}

fn apply_semver_token(iv: &mut Interval, token: &str) -> Option<()> {
    let split = token.find(|c: char| !matches!(c, '>' | '<' | '=' | '^' | '~')).unwrap_or(token.len());
    let (op, rest) = token.split_at(split);
    if rest.is_empty() || rest == "*" || rest.eq_ignore_ascii_case("x") {
        return Some(());
    }
    let wild = rest.len() > 2 && (rest.ends_with(".x") || rest.ends_with(".X") || rest.ends_with(".*"));
    let v = parse_ver(if wild { &rest[..rest.len() - 2] } else { rest })?;
    if wild {
        iv.tighten_lo(v.clone(), true);
        iv.tighten_hi(bump_last(&v), false);
        return Some(());
    }
    match op {
        "" | "=" | "==" => {
            iv.tighten_lo(v.clone(), true);
            iv.tighten_hi(v, true);
        }
        ">=" => iv.tighten_lo(v, true),
        ">" => iv.tighten_lo(v, false),
        "<=" => iv.tighten_hi(v, true),
        "<" => iv.tighten_hi(v, false),
        "^" => {
            iv.tighten_hi(vec![v[0] + 1], false);
            iv.tighten_lo(v, true);
        }
        "~" => {
            let up = if v.len() >= 2 { vec![v[0], v[1] + 1] } else { vec![v[0] + 1] };
            iv.tighten_hi(up, false);
            iv.tighten_lo(v, true);
        }
        _ => return None,
    }
    Some(())
}

/// Cú pháp semver của Fabric/Quilt: `>=1.20 <1.21`, `~1.20.1`, `1.20.x`, `1.20 || 1.21`.
pub(super) fn parse_semver_pred(s: &str) -> Option<Pred> {
    let mut alts = Vec::new();
    for part in s.split("||") {
        let tokens: Vec<&str> = part.split_whitespace().collect();
        if tokens.is_empty() {
            continue;
        }
        let mut iv = Interval::default();
        for t in tokens {
            apply_semver_token(&mut iv, t)?;
        }
        alts.push(iv);
    }
    (!alts.is_empty()).then_some(Pred(alts))
}

/// Cú pháp khoảng Maven của Forge/NeoForge: `[1.20,1.21)`, `[1.20.1]`, `(,1.21)`; số trần = tối thiểu.
pub(super) fn parse_maven_pred(s: &str) -> Option<Pred> {
    let s = s.trim();
    if !s.starts_with(['[', '(']) {
        let mut iv = Interval::default();
        iv.tighten_lo(parse_ver(s)?, true);
        return Some(Pred(vec![iv]));
    }
    let mut alts = Vec::new();
    let mut rest = s;
    while let Some(open) = rest.find(['[', '(']) {
        let close = rest[open..].find([']', ')'])? + open;
        let (open_ch, close_ch) = (rest.as_bytes()[open], rest.as_bytes()[close]);
        let inner = &rest[open + 1..close];
        let mut iv = Interval::default();
        let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
        if parts.len() == 1 {
            let v = parse_ver(parts[0])?;
            iv.tighten_lo(v.clone(), true);
            iv.tighten_hi(v, true);
        } else {
            if let Some(v) = parse_ver(parts[0]) {
                iv.tighten_lo(v, open_ch == b'[');
            }
            if let Some(v) = parts.get(1).and_then(|p| parse_ver(p)) {
                iv.tighten_hi(v, close_ch == b']');
            }
        }
        alts.push(iv);
        rest = &rest[close + 1..];
    }
    (!alts.is_empty()).then_some(Pred(alts))
}

/// Mọi số phiên bản Minecraft xuất hiện trong chuỗi điều kiện (làm ứng viên cho bước chọn).
fn version_tokens(s: &str) -> Vec<Ver> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for c in s.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_digit() || c == '.' {
            cur.push(c);
        } else {
            if let Some(v) = parse_ver(&cur).filter(|v| is_mc_ver(v)) {
                out.push(v);
            }
            cur.clear();
        }
    }
    out
}

// ------------------------------------------------------------------ đọc jar

#[derive(Debug, Clone, Default)]
pub(super) struct ModInfo {
    /// Loader mà jar khai báo (jar đa nền tảng có thể có nhiều).
    pub loaders: Vec<Loader>,
    /// Điều kiện phiên bản Minecraft (nếu mod khai báo).
    pub pred: Option<Pred>,
    pub tokens: Vec<Ver>,
}

fn read_entry<R: Read + std::io::Seek>(zip: &mut zip::ZipArchive<R>, name: &str) -> Option<String> {
    let mut f = zip.by_name(name).ok()?;
    if f.size() > 4 * 1024 * 1024 {
        return None;
    }
    let mut buf = Vec::with_capacity(f.size() as usize);
    f.read_to_end(&mut buf).ok()?;
    Some(String::from_utf8_lossy(&buf).trim_start_matches('\u{feff}').to_owned())
}

/// Giá trị chuỗi hoặc mảng chuỗi (OR) → một chuỗi điều kiện, `||` ngăn cách.
fn string_or_array(v: &serde_json::Value) -> Option<String> {
    match v {
        serde_json::Value::String(s) => Some(s.clone()),
        serde_json::Value::Array(a) => {
            let parts: Vec<&str> = a.iter().filter_map(|x| x.as_str()).collect();
            (!parts.is_empty()).then(|| parts.join(" || "))
        }
        _ => None,
    }
}

fn fabric_pred(text: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    string_or_array(v.get("depends")?.get("minecraft")?)
}

fn quilt_pred(text: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    let deps = v.get("quilt_loader")?.get("depends")?.as_array()?;
    deps.iter()
        .find(|d| d.get("id").and_then(|i| i.as_str()) == Some("minecraft"))
        .and_then(|d| d.get("versions"))
        .and_then(string_or_array)
}

fn toml_value(line: &str, key: &str) -> Option<String> {
    let rest = line.trim().strip_prefix(key)?.trim_start().strip_prefix('=')?;
    let rest = rest.trim();
    let quote = rest.chars().next().filter(|c| *c == '"' || *c == '\'')?;
    let inner = &rest[1..];
    Some(inner[..inner.find(quote)?].to_owned())
}

/// `versionRange` của phụ thuộc `minecraft` trong mods.toml / neoforge.mods.toml (đọc theo dòng, không cần thư viện TOML).
fn toml_minecraft_range(text: &str) -> Option<String> {
    let mut is_mc = false;
    let mut range: Option<String> = None;
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with('[') {
            if is_mc && range.is_some() {
                return range;
            }
            is_mc = false;
            range = None;
        } else if let Some(id) = toml_value(l, "modId") {
            is_mc = id == "minecraft";
        } else if let Some(r) = toml_value(l, "versionRange") {
            range = Some(r);
        }
    }
    if is_mc { range } else { None }
}

fn mcmod_info_version(text: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    let first = match &v {
        serde_json::Value::Array(a) => a.first()?.clone(),
        serde_json::Value::Object(o) => match o.get("modList") {
            Some(serde_json::Value::Array(a)) => a.first()?.clone(),
            _ => v.clone(),
        },
        _ => return None,
    };
    first.get("mcversion").and_then(|x| x.as_str()).filter(|s| !s.is_empty()).map(str::to_owned)
}

/// Đọc loader + điều kiện Minecraft từ một jar mod. `None` nếu không đọc được file nén.
pub(super) fn inspect_jar(path: &Path) -> Option<ModInfo> {
    let file = std::fs::File::open(path).ok()?;
    let mut zip = zip::ZipArchive::new(std::io::BufReader::new(file)).ok()?;
    let mut info = ModInfo::default();
    let mut preds: Vec<Pred> = Vec::new();
    let mut raw = String::new();
    let mut add = |p: Option<Pred>, s: &str, raw: &mut String| {
        if let Some(p) = p {
            preds.push(p);
            raw.push_str(s);
            raw.push(' ');
        }
    };

    let fabric = read_entry(&mut zip, "fabric.mod.json");
    let quilt = read_entry(&mut zip, "quilt.mod.json");
    if let Some(t) = &fabric {
        info.loaders.push(Loader::Fabric);
        if let Some(s) = fabric_pred(t) {
            add(parse_semver_pred(&s), &s, &mut raw);
        }
    }
    if let Some(t) = &quilt {
        info.loaders.push(Loader::Quilt);
        if fabric.is_none()
            && let Some(s) = quilt_pred(t)
        {
            add(parse_semver_pred(&s), &s, &mut raw);
        }
    }
    if let Some(t) = read_entry(&mut zip, "META-INF/neoforge.mods.toml") {
        info.loaders.push(Loader::NeoForge);
        if let Some(s) = toml_minecraft_range(&t) {
            add(parse_maven_pred(&s), &s, &mut raw);
        }
    }
    if let Some(t) = read_entry(&mut zip, "META-INF/mods.toml") {
        info.loaders.push(Loader::Forge);
        if let Some(s) = toml_minecraft_range(&t) {
            add(parse_maven_pred(&s), &s, &mut raw);
        }
    }
    if info.loaders.is_empty()
        && let Some(t) = read_entry(&mut zip, "mcmod.info")
    {
        info.loaders.push(Loader::Forge);
        if let Some(s) = mcmod_info_version(&t) {
            add(parse_maven_pred(&format!("[{s}]")), &s, &mut raw);
        }
    }
    // Jar đa nền tảng có nhiều điều kiện: mod chạy được khi một trong số đó đúng.
    info.pred = match preds.len() {
        0 => None,
        _ => Some(Pred(preds.into_iter().flat_map(|p| p.0).collect())),
    };
    info.tokens = version_tokens(&raw);
    Some(info)
}

/// Mod có chạy được trên loader của instance không (jar không khai báo gì — thư viện, coremod — thì cho qua).
pub(super) fn compatible(info: &ModInfo, loader: Loader, mc: &str) -> bool {
    if info.loaders.is_empty() || loader == Loader::Vanilla {
        return true;
    }
    info.loaders.iter().any(|l| {
        *l == loader
            || (loader == Loader::Quilt && *l == Loader::Fabric)
            // NeoForge 1.20.1 vẫn nạp mods.toml của Forge; từ 1.20.2 trở đi thì không.
            || (loader == Loader::NeoForge && *l == Loader::Forge && mc == "1.20.1")
    })
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Inferred {
    pub loader: Option<Loader>,
    pub mc: Option<String>,
}

/// Tổng hợp từ nhiều jar: loader chiếm đa số, bản Minecraft được nhiều mod chấp nhận nhất.
pub(super) fn infer(infos: &[ModInfo]) -> Inferred {
    let mut votes: HashMap<Loader, u32> = HashMap::new();
    for i in infos {
        // Mod Quilt-only mới tính cho Quilt; mod Fabric chạy được cả hai nên chỉ tính cho Fabric.
        for l in &i.loaders {
            if *l == Loader::Quilt && i.loaders.contains(&Loader::Fabric) {
                continue;
            }
            *votes.entry(*l).or_default() += 1;
        }
    }
    let order = [Loader::Fabric, Loader::NeoForge, Loader::Forge, Loader::Quilt];
    let loader = order
        .iter()
        .copied()
        .filter(|l| votes.contains_key(l))
        .max_by_key(|l| (votes[l], std::cmp::Reverse(order.iter().position(|o| o == l))));

    let relevant: Vec<&ModInfo> = infos
        .iter()
        .filter(|i| {
            i.pred.is_some()
                && loader.is_none_or(|l| {
                    i.loaders.is_empty()
                        || i.loaders.contains(&l)
                        || (l == Loader::Quilt && i.loaders.contains(&Loader::Fabric))
                })
        })
        .collect();
    let mut mentions: HashMap<Ver, u32> = HashMap::new();
    for i in &relevant {
        for t in &i.tokens {
            *mentions.entry(t.clone()).or_default() += 1;
        }
    }
    let best = mentions
        .iter()
        .map(|(v, m)| {
            let accepted = relevant.iter().filter(|i| i.pred.as_ref().is_some_and(|p| p.accepts(v))).count();
            (accepted, *m, v.clone())
        })
        .max_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then_with(|| cmp_ver(&a.2, &b.2)));
    // Dưới một nửa số mod đồng ý thì không đủ chắc: để người chơi tự chọn.
    let mc = best.filter(|(acc, ..)| *acc * 2 >= relevant.len() && *acc > 0).map(|(_, _, v)| ver_string(&v));
    Inferred { loader, mc }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> Ver {
        parse_ver(s).unwrap()
    }

    #[test]
    fn version_ids() {
        let h = parse_version_id("fabric-loader-0.16.10-1.21.4");
        assert_eq!((h.mc.as_deref(), h.loader), (Some("1.21.4"), Some(Loader::Fabric)));
        let h = parse_version_id("1.20.1-forge-47.3.0");
        assert_eq!((h.mc.as_deref(), h.loader), (Some("1.20.1"), Some(Loader::Forge)));
        let h = parse_version_id("1.12.2-forge1.12.2-14.23.5.2860");
        assert_eq!((h.mc.as_deref(), h.loader), (Some("1.12.2"), Some(Loader::Forge)));
        let h = parse_version_id("neoforge-21.1.77");
        assert_eq!((h.mc.as_deref(), h.loader), (Some("1.21.1"), Some(Loader::NeoForge)));
        let h = parse_version_id("neoforge-21.0.5-beta");
        assert_eq!(h.mc.as_deref(), Some("1.21"));
        let h = parse_version_id("Fabric 1.21.4");
        assert_eq!((h.mc.as_deref(), h.loader), (Some("1.21.4"), Some(Loader::Fabric)));
        let h = parse_version_id("quilt-loader-0.26.0-1.21");
        assert_eq!((h.mc.as_deref(), h.loader), (Some("1.21"), Some(Loader::Quilt)));
        let h = parse_version_id("1.21.4-OptiFine_HD_U_J1");
        assert_eq!((h.mc.as_deref(), h.loader), (Some("1.21.4"), None));
        let h = parse_version_id("26.1.2");
        assert_eq!((h.mc.as_deref(), h.loader), (Some("26.1.2"), None));
        // Số Forge (47.3.0) không bị nhận nhầm là bản Minecraft kiểu mới.
        let h = parse_version_id("forge-47.3.0");
        assert_eq!(h.mc, None);
        let h = parse_version_id("latest-release");
        assert_eq!((h.mc, h.loader), (None, None));
    }

    #[test]
    fn semver_ranges() {
        let p = parse_semver_pred(">=1.20 <1.21").unwrap();
        assert!(p.accepts(&v("1.20.4")) && !p.accepts(&v("1.21")) && !p.accepts(&v("1.19.4")));
        let p = parse_semver_pred("~1.21.1").unwrap();
        assert!(p.accepts(&v("1.21.1")) && p.accepts(&v("1.21.4")) && !p.accepts(&v("1.22")) && !p.accepts(&v("1.21")));
        let p = parse_semver_pred("1.20.x").unwrap();
        assert!(p.accepts(&v("1.20")) && p.accepts(&v("1.20.6")) && !p.accepts(&v("1.21")));
        let p = parse_semver_pred("1.20.1 || 1.20.4").unwrap();
        assert!(p.accepts(&v("1.20.4")) && !p.accepts(&v("1.20.2")));
        assert!(parse_semver_pred("*").unwrap().accepts(&v("1.8.9")));
    }

    #[test]
    fn maven_ranges() {
        let p = parse_maven_pred("[1.20,1.21)").unwrap();
        assert!(p.accepts(&v("1.20.1")) && !p.accepts(&v("1.21")));
        let p = parse_maven_pred("[1.20.1]").unwrap();
        assert!(p.accepts(&v("1.20.1")) && !p.accepts(&v("1.20.2")));
        let p = parse_maven_pred("(,1.21)").unwrap();
        assert!(p.accepts(&v("1.8")) && !p.accepts(&v("1.21")));
        let p = parse_maven_pred("[1.20,1.20.2),[1.21,)").unwrap();
        assert!(p.accepts(&v("1.20.1")) && !p.accepts(&v("1.20.4")) && p.accepts(&v("1.21.4")));
    }

    #[test]
    fn toml_range() {
        let t = "[[mods]]\nmodId=\"x\"\n[[dependencies.x]]\n modId=\"neoforge\"\n versionRange=\"[21,)\"\n[[dependencies.x]]\n modId=\"minecraft\"\n type=\"required\"\n versionRange=\"[1.21,1.22)\"\n";
        assert_eq!(toml_minecraft_range(t).as_deref(), Some("[1.21,1.22)"));
        let t = "[[dependencies.x]]\n versionRange = \"[1.20.1]\"\n modId = \"minecraft\"\n";
        assert_eq!(toml_minecraft_range(t).as_deref(), Some("[1.20.1]"));
    }

    fn info(loaders: &[Loader], pred: &str) -> ModInfo {
        ModInfo { loaders: loaders.to_vec(), pred: parse_semver_pred(pred), tokens: version_tokens(pred) }
    }

    #[test]
    fn infers_majority() {
        let infos = vec![
            info(&[Loader::Fabric], "~1.21.4"),
            info(&[Loader::Fabric], ">=1.21"),
            info(&[Loader::Fabric], "1.21.4"),
            info(&[Loader::Forge], "1.20.1"),
            info(&[], "*"),
        ];
        let r = infer(&infos);
        assert_eq!((r.loader, r.mc.as_deref()), (Some(Loader::Fabric), Some("1.21.4")));
        assert_eq!(infer(&[]), Inferred::default());
    }

    #[test]
    fn compatibility() {
        let fabric = info(&[Loader::Fabric], "*");
        assert!(compatible(&fabric, Loader::Fabric, "1.21") && compatible(&fabric, Loader::Quilt, "1.21"));
        assert!(!compatible(&fabric, Loader::Forge, "1.21"));
        let forge = info(&[Loader::Forge], "*");
        assert!(compatible(&forge, Loader::NeoForge, "1.20.1") && !compatible(&forge, Loader::NeoForge, "1.21.1"));
        assert!(compatible(&info(&[], "*"), Loader::Forge, "1.21"));
    }
}
