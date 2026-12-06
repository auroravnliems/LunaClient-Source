//! Cosmetics mô hình LunaClient (đầu / lưng / vai / hông) trên Horizon — cùng gói, cùng cách đặt như mod Java
//! (`cosmetic/LunaModel.java`, `cosmetic/ItemModel.java`, `cosmetic/CosmeticLayer.java`), vẽ qua hook người chơi của
//! Horizon (`game/interface/luna_cosmetics.rs`) như cosmetics gốc của Horizon nhưng KHÔNG qua cửa hàng / giới hạn của họ.
//!
//! - `model.json`: cây phần Box UV (khối lập phương, gốc ở cổ) → mỗi nút một `Mesh` (pivot + xoay ZYX như `ModelPart`).
//! - `item.json` (mô hình vật phẩm Java, UV từng mặt): chuỗi biến đổi của `ItemModel.place` thành các `Mesh` lồng nhau, mỗi
//!   tầng một phép (dịch / xoay một trục / co giãn). Mặt `#1` (texture động) là lớp riêng phát sáng; Horizon chưa chạy
//!   khung động → dùng khung đầu.
//! - Texture vào ô 64×64 của atlas (`SpriteStore`); ảnh lớn hơn thu về 64×64 (UV đã theo tỉ lệ nên vẫn khớp).
//!
//! `capes.rs` (luồng mạng) báo ai mặc gì (`set_worn`) và tải gói (`ensure`); game chỉ đọc món đã dựng (`worn`).

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::sync::{Arc, Mutex, MutexGuard};

use horizon_hooks::players::{Bone, Mesh, Quad};
use serde_json::Value;

/// Một lớp vẽ: một mesh + một texture (ô atlas `sprite`).
pub struct Layer {
    pub mesh: Arc<Mesh>,
    pub sprite: u64,
    /// 64×64 RGBA.
    pub rgba: Arc<Vec<u8>>,
    /// Phát sáng (mặt `#1` của trượng, như FULL_BRIGHT ở mod Java).
    pub glow: bool,
}

pub struct LunaItem {
    /// head | back | shoulder | hip — mũ ẩn khi đội mũ giáp (như mod).
    pub slot: String,
    pub bone: Bone,
    pub layers: Vec<Layer>,
}

#[derive(Default)]
struct State {
    worn: HashMap<u128, Vec<String>>,
    built: HashMap<String, Arc<LunaItem>>,
    failed: HashSet<String>,
    next_sprite: u64,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut g: MutexGuard<'_, Option<State>> = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(State::default))
}

/// Ô sprite riêng của Luna: bit cao "LUNA" để không trùng id của cosmetics Horizon (1, 2, 3…).
const SPRITE_BASE: u64 = 0x4C55_4E41_0000_0000;

/// Thay toàn bộ (tra cứu đầy đủ) hoặc từng người: uuid → khoá gói "id@version" của các ô mô hình.
pub fn set_worn(full: bool, worn: HashMap<u128, Vec<String>>) {
    with(|s| {
        if full {
            s.worn = worn;
        } else {
            s.worn.extend(worn);
        }
        s.worn.retain(|_, v| !v.is_empty());
        // Món không còn ai mặc: bỏ (texture trong atlas tự hết hạn khi không ai vẽ).
        let used: HashSet<&String> = s.worn.values().flatten().collect();
        s.built.retain(|k, _| used.contains(k));
    });
}

pub fn forget(uuid: u128) {
    with(|s| {
        s.worn.remove(&uuid);
    });
}

/// Món đã dựng xong mà `uuid` đang mặc.
pub fn worn(uuid: u128) -> Vec<Arc<LunaItem>> {
    with(|s| s.worn.get(&uuid).map(|keys| keys.iter().filter_map(|k| s.built.get(k).cloned()).collect()).unwrap_or_default())
}

/// Ảnh của ô sprite `id` (game gọi khi atlas chưa có).
pub fn sprite_image(id: u64) -> Option<Arc<Vec<u8>>> {
    with(|s| s.built.values().flat_map(|i| i.layers.iter()).find(|l| l.sprite == id).map(|l| l.rgba.clone()))
}

/// Khoá cần tải (chưa dựng, chưa hỏng).
pub fn missing() -> Vec<String> {
    with(|s| {
        let mut out: Vec<String> =
            s.worn.values().flatten().filter(|k| !s.built.contains_key(*k) && !s.failed.contains(*k)).cloned().collect();
        out.sort();
        out.dedup();
        out
    })
}

/// Dựng gói `key` từ zip (luồng mạng gọi). Lỗi → nhớ để khỏi thử lại liên tục.
pub fn install(key: &str, zip: &[u8]) {
    match build(zip) {
        Ok((slot, bone, layers)) => with(|s| {
            let layers = layers
                .into_iter()
                .map(|(mesh, rgba, glow)| {
                    s.next_sprite += 1;
                    Layer { mesh: Arc::new(mesh), sprite: SPRITE_BASE + s.next_sprite, rgba: Arc::new(rgba), glow }
                })
                .collect();
            s.built.insert(key.to_owned(), Arc::new(LunaItem { slot, bone, layers }));
        }),
        Err(e) => {
            log::warn!("LunaClient: cosmetic {key} không dựng được: {e}");
            with(|s| s.failed.insert(key.to_owned()));
        }
    }
}

pub fn failed(key: &str) {
    with(|s| s.failed.insert(key.to_owned()));
}

// ---------------------------------------------------------------------------------------------- dựng

type V3 = [f32; 3];
type Built = (String, Bone, Vec<(Mesh, Vec<u8>, bool)>);

fn read_zip(zip: &[u8]) -> Result<HashMap<String, Vec<u8>>, String> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(zip)).map_err(|e| e.to_string())?;
    let mut out = HashMap::new();
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| e.to_string())?;
        let Ok(name) = f.name().map(|n| n.into_owned()) else { continue };
        let wanted = matches!(name.as_str(), "cosmetic.json" | "model.json" | "item.json" | "texture.png") || name == "frames/000.png";
        if !wanted {
            continue;
        }
        if f.size() > 4 << 20 {
            return Err("tệp quá lớn".into());
        }
        let mut b = Vec::new();
        (&mut f).take(4 << 20).read_to_end(&mut b).map_err(|e| e.to_string())?;
        out.insert(name, b);
    }
    Ok(out)
}

/// PNG → 64×64 RGBA (thu / phóng giữ tỉ lệ UV).
fn slot_texture(png: &[u8]) -> Result<Vec<u8>, String> {
    let (w, h, rgba) = crate::hud::decode_bytes(png).map_err(|e| e.to_string())?;
    if w == 0 || h == 0 || w > 4096 || h > 4096 {
        return Err("texture lạ".into());
    }
    Ok(if w == 64 && h == 64 { rgba } else { super::capes::resample(&rgba, w, h, 64, 64) })
}

fn vec3(v: Option<&Value>, def: f32) -> V3 {
    let mut out = [def; 3];
    if let Some(a) = v.and_then(Value::as_array) {
        for (i, x) in a.iter().take(3).enumerate() {
            let f = x.as_f64().unwrap_or(def as f64) as f32;
            out[i] = if f.is_finite() && f.abs() <= 512.0 { f } else { def };
        }
    }
    out
}

fn build(zip: &[u8]) -> Result<Built, String> {
    let files = read_zip(zip)?;
    let meta: Value = serde_json::from_slice(files.get("cosmetic.json").ok_or("thiếu cosmetic.json")?).map_err(|e| e.to_string())?;
    let slot = meta.get("kind").and_then(Value::as_str).unwrap_or_default().to_owned();
    if slot == "cape" {
        return Err("cape vẽ ở capes.rs".into());
    }
    let tex = slot_texture(files.get("texture.png").ok_or("thiếu texture.png")?)?;
    if let Some(item) = files.get("item.json") {
        let item: Value = serde_json::from_slice(item).map_err(|e| e.to_string())?;
        let placement = meta.get("placement").cloned().unwrap_or(Value::Null);
        let (bone, wrap) = item_placement(&placement, &item)?;
        let (base, anim) = item_quads(&item)?;
        let mut layers = vec![(wrap(base, "luna_item"), tex.clone(), false)];
        if !anim.is_empty() {
            let anim_tex = match files.get("frames/000.png") {
                Some(png) => slot_texture(png)?,
                None => tex,
            };
            let glow = placement.get("glow").and_then(Value::as_bool).unwrap_or(true);
            layers.push((wrap(anim, "luna_item_glow"), anim_tex, glow));
        }
        return Ok((slot, bone, layers));
    }
    let model: Value = serde_json::from_slice(files.get("model.json").ok_or("thiếu model.json / item.json")?).map_err(|e| e.to_string())?;
    let bone = if model.get("attach").and_then(Value::as_str) == Some("body") { Bone::Body } else { Bone::Head };
    let size = model.get("textureSize").and_then(Value::as_array).ok_or("thiếu textureSize")?;
    let tw = size.first().and_then(Value::as_f64).unwrap_or(64.0) as f32;
    let th = size.get(1).and_then(Value::as_f64).unwrap_or(64.0) as f32;
    if !(tw >= 1.0 && th >= 1.0) {
        return Err("textureSize lạ".into());
    }
    let mut count = 0;
    let root = model_node(model.get("root").ok_or("thiếu root")?, [0.0; 9], tw, th, &mut count, 0, "luna_model")?;
    Ok((slot, bone, vec![(root, tex, false)]))
}

// ---- model.json (Box UV)

fn model_node(node: &Value, pose: [f32; 9], tw: f32, th: f32, count: &mut usize, depth: usize, name: &str) -> Result<Mesh, String> {
    if depth > 16 {
        return Err("lồng quá sâu".into());
    }
    let mut quads = Vec::new();
    for c in node.get("cubes").and_then(Value::as_array).into_iter().flatten() {
        *count += 1;
        if *count > 512 {
            return Err("quá nhiều khối".into());
        }
        let o = vec3(c.get("origin"), 0.0);
        let s = vec3(c.get("size"), 0.0);
        let uv = c.get("uv").and_then(Value::as_array).ok_or("khối thiếu uv")?;
        let u = uv.first().and_then(Value::as_f64).unwrap_or(0.0) as f32;
        let v = uv.get(1).and_then(Value::as_f64).unwrap_or(0.0) as f32;
        let inflate = c.get("inflate").and_then(Value::as_f64).unwrap_or(0.0) as f32;
        let mirror = c.get("mirror").and_then(Value::as_bool).unwrap_or(false);
        quads.extend(box_quads(u, v, o, s, inflate, mirror, tw, th));
    }
    let mut children = Vec::new();
    for (i, k) in node.get("children").and_then(Value::as_array).into_iter().flatten().enumerate() {
        let p = vec3(k.get("pivot"), 0.0);
        let r = vec3(k.get("rotation"), 0.0);
        let child = [p[0], p[1], p[2], r[0], r[1], r[2], 1.0, 1.0, 1.0];
        children.push(model_node(k, child, tw, th, count, depth + 1, &format!("{name}_{i}"))?);
    }
    Ok(Mesh::new(name.to_owned(), pose, quads, children))
}

/// Pháp tuyến hướng ra ngoài: tích chéo hai cạnh, đảo nếu ngược với hướng từ tâm khối ra mặt.
fn quad(p: [V3; 4], uv: [[f32; 2]; 4], out: V3) -> Option<Quad> {
    let e1 = [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]];
    let e2 = [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]];
    let mut n = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if len < 1e-6 {
        return None;
    }
    n = [n[0] / len, n[1] / len, n[2] / len];
    if n[0] * out[0] + n[1] * out[1] + n[2] * out[2] < 0.0 {
        n = [-n[0], -n[1], -n[2]];
    }
    let v = |i: usize| [p[i][0], p[i][1], p[i][2], uv[i][0], uv[i][1]];
    Some(Quad::new(n, [v(0), v(1), v(2), v(3)]))
}

/// `ModelPart.Cube` của game (giống `boxQuads` ở launcher).
#[allow(clippy::too_many_arguments)]
fn box_quads(u: f32, v: f32, o: V3, s: V3, g: f32, mirror: bool, tw: f32, th: f32) -> Vec<Quad> {
    let [w, h, d] = s;
    let (mut x1, y1, z1) = (o[0] - g, o[1] - g, o[2] - g);
    let (mut x2, y2, z2) = (o[0] + w + g, o[1] + h + g, o[2] + d + g);
    if mirror {
        std::mem::swap(&mut x1, &mut x2);
    }
    let (v1, v2, v3, v4) = ([x1, y1, z1], [x2, y1, z1], [x2, y2, z1], [x1, y2, z1]);
    let (v5, v6, v7, v8) = ([x1, y1, z2], [x2, y1, z2], [x2, y2, z2], [x1, y2, z2]);
    let (j, k, l, m, n, oo) = (u, u + d, u + d + w, u + d + w + w, u + d + w + d, u + d + w + d + w);
    let (p, q, r) = (v, v + d, v + d + h);
    let c = [o[0] + w / 2.0, o[1] + h / 2.0, o[2] + d / 2.0];
    let face = |vs: [V3; 4], u1: f32, vv1: f32, u2: f32, vv2: f32| {
        let uv = [[u2 / tw, vv1 / th], [u1 / tw, vv1 / th], [u1 / tw, vv2 / th], [u2 / tw, vv2 / th]];
        let mid = [0, 1, 2].map(|a| vs.iter().map(|x| x[a]).sum::<f32>() / 4.0 - c[a]);
        quad(vs, uv, mid)
    };
    [
        face([v6, v5, v1, v2], k, p, l, q),
        face([v3, v4, v8, v7], l, q, m, p),
        face([v1, v5, v8, v4], j, q, k, r),
        face([v2, v1, v4, v3], k, q, l, r),
        face([v6, v2, v3, v7], l, q, n, r),
        face([v5, v6, v7, v8], n, q, oo, r),
    ]
    .into_iter()
    .flatten()
    .collect()
}

// ---- item.json (vật phẩm Java)

fn corners(dir: &str, a: V3, b: V3) -> Option<[V3; 4]> {
    let ([x1, y1, z1], [x2, y2, z2]) = (a, b);
    Some(match dir {
        "north" => [[x2, y2, z1], [x2, y1, z1], [x1, y1, z1], [x1, y2, z1]],
        "south" => [[x1, y2, z2], [x1, y1, z2], [x2, y1, z2], [x2, y2, z2]],
        "east" => [[x2, y2, z2], [x2, y1, z2], [x2, y1, z1], [x2, y2, z1]],
        "west" => [[x1, y2, z1], [x1, y1, z1], [x1, y1, z2], [x1, y2, z2]],
        "up" => [[x1, y2, z1], [x1, y2, z2], [x2, y2, z2], [x2, y2, z1]],
        "down" => [[x1, y1, z2], [x1, y1, z1], [x2, y1, z1], [x2, y1, z2]],
        _ => return None,
    })
}

/// Mặt theo texture (#0, #1) như `ItemModel.addElement`: toạ độ pixel 0–16, UV 0–1.
fn item_quads(item: &Value) -> Result<(Vec<Quad>, Vec<Quad>), String> {
    let els = item.get("elements").and_then(Value::as_array).ok_or("item.json thiếu elements")?;
    if els.len() > 1024 {
        return Err("quá nhiều elements".into());
    }
    let (mut base, mut anim) = (Vec::new(), Vec::new());
    for e in els {
        let from = vec3(e.get("from"), 0.0);
        let to = vec3(e.get("to"), 0.0);
        let rot = e.get("rotation");
        let angle = rot.and_then(|r| r.get("angle")).and_then(Value::as_f64).unwrap_or(0.0) as f32;
        let axis = rot.and_then(|r| r.get("axis")).and_then(Value::as_str).unwrap_or("y");
        let origin = vec3(rot.and_then(|r| r.get("origin")), 8.0);
        let rescale = rot.and_then(|r| r.get("rescale")).and_then(Value::as_bool).unwrap_or(false);
        let (sin, cos) = angle.to_radians().sin_cos();
        let grow = if rescale && cos.abs() > 1e-4 { 1.0 / cos } else { 1.0 };
        for (dir, face) in e.get("faces").and_then(Value::as_object).into_iter().flatten() {
            let Some(c) = corners(dir, from, to) else { continue };
            let uv = face.get("uv").and_then(Value::as_array);
            let f = |i: usize, d: f32| uv.and_then(|a| a.get(i)).and_then(Value::as_f64).map_or(d, |x| x as f32);
            let (u1, v1, u2, v2) = (f(0, 0.0), f(1, 0.0), f(2, 16.0), f(3, 16.0));
            let uvs = [[u1, v1], [u1, v2], [u2, v2], [u2, v1]];
            let steps = ((face.get("rotation").and_then(Value::as_i64).unwrap_or(0) / 90) & 3) as usize;
            let mut p = [[0.0; 3]; 4];
            let mut t = [[0.0; 2]; 4];
            for i in 0..4 {
                let (x, y, z) = (c[i][0] - origin[0], c[i][1] - origin[1], c[i][2] - origin[2]);
                let (mut nx, mut ny, mut nz) = (x, y, z);
                match axis {
                    "x" => (ny, nz) = ((y * cos - z * sin) * grow, (y * sin + z * cos) * grow),
                    "y" => (nx, nz) = ((x * cos + z * sin) * grow, (-x * sin + z * cos) * grow),
                    "z" => (nx, ny) = ((x * cos - y * sin) * grow, (x * sin + y * cos) * grow),
                    _ => {}
                }
                p[i] = [nx + origin[0], ny + origin[1], nz + origin[2]];
                let uv = uvs[(i + steps) & 3];
                t[i] = [uv[0] / 16.0, uv[1] / 16.0];
            }
            // (c1 − c0) × (c3 − c0) hướng ra ngoài (như mod).
            let a = [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]];
            let b = [p[3][0] - p[0][0], p[3][1] - p[0][1], p[3][2] - p[0][2]];
            let out = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
            let target = if face.get("texture").and_then(Value::as_str) == Some("#1") { &mut anim } else { &mut base };
            target.extend(quad(p, t, out));
        }
    }
    Ok((base, anim))
}

fn op(name: &str, pose: [f32; 9], child: Mesh) -> Mesh {
    Mesh::new(name.to_owned(), pose, Vec::new(), vec![child])
}

/// Chuỗi `ItemModel.place` (mỗi phép một tầng, đúng thứ tự PoseStack) quanh các mặt.
#[allow(clippy::type_complexity)]
fn item_placement(placement: &Value, item: &Value) -> Result<(Bone, Box<dyn Fn(Vec<Quad>, &str) -> Mesh>), String> {
    let mode = placement.get("mode").and_then(Value::as_str).unwrap_or("head").to_owned();
    let bone = if placement.get("attach").and_then(Value::as_str) == Some("body") { Bone::Body } else { Bone::Head };
    let (t, r, s) = match mode.as_str() {
        "head" => {
            let h = item.get("display").and_then(|d| d.get("head"));
            let t = vec3(h.and_then(|h| h.get("translation")), 0.0).map(|x| x.clamp(-80.0, 80.0));
            let r = vec3(h.and_then(|h| h.get("rotation")), 0.0);
            let s = vec3(h.and_then(|h| h.get("scale")), 1.0).map(|x| x.clamp(-4.0, 4.0));
            (t, r, s)
        }
        "custom" => (
            vec3(placement.get("translation"), 0.0),
            vec3(placement.get("rotation"), 0.0),
            vec3(placement.get("scale"), 1.0),
        ),
        _ => return Err(format!("placement lạ: {mode}")),
    };
    let head = mode == "head";
    let wrap = move |quads: Vec<Quad>, name: &str| {
        let n = |k: &str| format!("{name}_{k}");
        let id = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
        let with = |f: &dyn Fn(&mut [f32; 9])| {
            let mut p = id;
            f(&mut p);
            p
        };
        // Trong cùng (áp vào đỉnh trước): dịch −8 px (−0,5 khối).
        let mut m = Mesh::new(n("faces"), with(&|p| p[0..3].copy_from_slice(&[-8.0, -8.0, -8.0])), quads, Vec::new());
        m = op(&n("scale"), with(&|p| p[6..9].copy_from_slice(&s)), m);
        // rotationXYZ = Rx·Ry·Rz → Rx ngoài cùng.
        m = op(&n("rz"), with(&|p| p[5] = r[2].to_radians()), m);
        m = op(&n("ry"), with(&|p| p[4] = r[1].to_radians()), m);
        m = op(&n("rx"), with(&|p| p[3] = r[0].to_radians()), m);
        m = op(&n("move"), with(&|p| p[0..3].copy_from_slice(&t)), m);
        m = op(
            &n("flip"),
            with(&|p| p[6..9].copy_from_slice(&if head { [0.625, -0.625, -0.625] } else { [1.0, -1.0, -1.0] })),
            m,
        );
        m = op(&n("turn"), with(&|p| p[4] = std::f32::consts::PI), m);
        if head {
            m = op(&n("lift"), with(&|p| p[1] = -4.0), m);
        }
        m
    };
    Ok((bone, Box::new(wrap)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(m: &Mesh) -> usize {
        m.quads.len() + m.children.iter().map(count).sum::<usize>()
    }

    #[test]
    fn khoi_box_uv_du_6_mat() {
        let q = box_quads(0.0, 0.0, [-4.0, -8.0, -4.0], [8.0, 8.0, 8.0], 0.0, false, 64.0, 64.0);
        assert_eq!(q.len(), 6);
        // Mặt bắc (thứ 4) là mặt trước: UV (8..16, 8..16)/64, pháp tuyến −Z.
        let north = &q[3];
        assert!(north.normal[2] < -0.99);
        let us: Vec<f32> = north.vertices.iter().map(|v| v[3] * 64.0).collect();
        assert!(us.contains(&8.0) && us.contains(&16.0));
        // Khối dày 0: mặt dẹt bị bỏ.
        assert_eq!(box_quads(0.0, 0.0, [0.0; 3], [4.0, 4.0, 0.0], 0.0, false, 64.0, 64.0).len(), 2);
    }

    #[test]
    fn vat_pham_dat_dung_tang() {
        let item = serde_json::json!({
            "elements": [{"from": [0, 0, 0], "to": [16, 16, 16], "faces": {
                "north": {"uv": [0, 0, 16, 16], "texture": "#0"},
                "up": {"uv": [0, 0, 16, 16], "texture": "#1"}
            }}],
            "display": {"head": {"translation": [0, 100, 0]}}
        });
        let (bone, wrap) = item_placement(&serde_json::json!({"mode": "head"}), &item).unwrap();
        assert_eq!(bone, Bone::Head);
        let (base, anim) = item_quads(&item).unwrap();
        assert_eq!((base.len(), anim.len()), (1, 1));
        let m = wrap(base, "x");
        assert_eq!(m.name, "x_lift");
        assert_eq!(m.pose[1], -4.0);
        // translation bị kẹp ±80 như game.
        fn find<'a>(m: &'a Mesh, n: &str) -> Option<&'a Mesh> {
            if m.name == n { Some(m) } else { m.children.iter().find_map(|c| find(c, n)) }
        }
        assert_eq!(find(&m, "x_move").unwrap().pose[1], 80.0);
        assert_eq!(count(&m), 1);
    }

    #[test]
    fn cape_khong_dung_o_day() {
        assert!(build(b"not zip").is_err());
    }
}
