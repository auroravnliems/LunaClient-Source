//! Rewind (giống mod Java `features/Feature.java` REWIND): luôn giữ ≥30 giây vừa chơi, bấm F7 để lưu thành bản ghi
//! `.mcpr` trong `recordings/` (mở bằng Replay Studio của Horizon: Tuỳ chọn → Horizon Settings → Replay Studio).
//!
//! Dựng trên bộ ghi gói tin sẵn có của Horizon (`studio::StudioRecorder`, ghi trên luồng riêng): khe ghi của kết nối chỉ
//! nhận một bộ ghi, nên Luna cắm vào một [`Handle`] chuyển gói tin cho tối đa 2 ĐOẠN ghi chạy so le nhau [`STAGGER`].
//! Mỗi đoạn bắt đầu bằng ảnh chụp thế giới (game làm, `dump_world_snapshot_to_recorder`) và sống tối đa [`LIFE`]: lúc nào
//! cũng có một đoạn đã chạy được 30–60 giây → F7 lưu đoạn đó. Đoạn hết hạn bị dừng + xoá trên luồng nền (đóng file zip
//! không làm khựng khung hình). Đoạn đang ghi nằm ở `recordings/.luna-rewind/` (trình duyệt bản ghi không liệt kê).

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use horizon_protocol::packets::play;

use crate::net::{PacketRecorder, RecorderStatus};
use crate::studio::StudioRecorder;

use super::mods;

/// Khoảng cách giữa hai lần bắt đầu đoạn mới.
pub const STAGGER: Duration = Duration::from_secs(30);
/// Đoạn sống lâu nhất (= STAGGER × 2): khi đoạn cũ hết hạn, đoạn kia vừa đủ 30 giây.
pub const LIFE: Duration = Duration::from_secs(60);

struct Seg {
    rec: StudioRecorder,
    started: Instant,
}

/// Các đoạn đang ghi, cũ trước. `serial` = kết nối mà [`Handle`] đang cắm (0 = chưa cắm).
struct State {
    segs: Vec<Seg>,
    serial: u64,
}

static STATE: Mutex<State> = Mutex::new(State { segs: Vec::new(), serial: 0 });

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn on() -> bool {
    super::active().is_some_and(|c| !c.blocked("rewind")) && mods::on("rewind", false)
}

/// Thư mục đoạn đang ghi.
pub fn temp_dir() -> PathBuf {
    PathBuf::from("recordings").join(".luna-rewind")
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

/// Việc cần làm cho kết nối `serial` lúc này (game gọi mỗi khung).
#[derive(Debug, PartialEq, Eq)]
pub enum Need {
    Nothing,
    /// Cắm [`Handle`] vào kết nối (khe ghi đang trống) rồi bắt đầu đoạn đầu.
    Install,
    /// Bắt đầu đoạn mới (đã cắm).
    NewSegment,
}

/// Quyết định theo thời gian của các đoạn (tách riêng để test): `ages` = tuổi các đoạn, cũ trước.
pub fn plan(installed: bool, ages: &[Duration]) -> (usize, bool) {
    // Trả về (số đoạn cũ cần bỏ, có cần đoạn mới không).
    let expired = ages.iter().take_while(|a| **a >= LIFE).count();
    let left = &ages[expired..];
    let need_new = installed && left.last().is_none_or(|a| *a >= STAGGER);
    (expired, need_new)
}

/// Mỗi khung: bỏ đoạn hết hạn, cho biết có cần cắm / đoạn mới không. `slot_free` = khe ghi của kết nối đang trống.
pub fn tick(serial: u64, slot_free: bool) -> Need {
    let mut s = state();
    if s.serial != serial {
        // Kết nối khác (hoặc đã rời): Handle cũ đã rơi cùng kết nối cũ → dọn đoạn mồ côi.
        drop_segs(std::mem::take(&mut s.segs));
        s.serial = 0;
    }
    if s.serial == 0 {
        return if slot_free { Need::Install } else { Need::Nothing };
    }
    let ages: Vec<Duration> = s.segs.iter().map(|g| g.started.elapsed()).collect();
    let (expired, need_new) = plan(true, &ages);
    if expired > 0 {
        let old: Vec<Seg> = s.segs.drain(..expired).collect();
        drop_segs(old);
    }
    if need_new { Need::NewSegment } else { Need::Nothing }
}

/// Đã cắm Handle vào kết nối `serial`. Dọn tệp đoạn ghi bỏ dở của lần chơi trước (tắt game khi đang ghi) — chỉ tệp cũ
/// hơn [`STALE`], khỏi đụng đoạn vừa lưu bằng F7 còn đang đóng file.
pub fn installed(serial: u64) {
    state().serial = serial;
    let _ = std::thread::Builder::new().name("luna-rewind-clean".into()).spawn(|| {
        let Ok(dir) = std::fs::read_dir(temp_dir()) else { return };
        for e in dir.flatten() {
            let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|a| a > STALE);
            if old && e.file_type().is_ok_and(|t| t.is_file()) {
                remove(&e.path());
            }
        }
    });
}

/// Tệp trong thư mục tạm cũ hơn chừng này (không đoạn đang ghi nào để yên lâu thế) là đồ bỏ dở.
const STALE: Duration = Duration::from_secs(120);

/// Tắt Rewind / rời thế giới: quên kết nối, dọn đoạn (Handle trong khe tự rỗng — game gỡ nó bằng `stop_recording`).
pub fn reset() {
    let mut s = state();
    s.serial = 0;
    drop_segs(std::mem::take(&mut s.segs));
}

/// Có đang cắm vào kết nối `serial` không.
pub fn is_installed(serial: u64) -> bool {
    serial != 0 && state().serial == serial
}

/// Tạo bộ ghi cho đoạn mới (chưa nhận gói tin nào). Game ghi ảnh chụp thế giới vào nó rồi gọi [`push`].
pub fn new_recorder(server: String, singleplayer: bool) -> std::io::Result<StudioRecorder> {
    let dir = temp_dir();
    std::fs::create_dir_all(&dir)?;
    static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = dir.join(format!("seg_{}_{n}.mcpr", now_secs()));
    let meta = crate::studio::mcpr::Metadata::new(server, singleplayer, horizon_core::release::VERSION.into());
    StudioRecorder::start(path, meta)
}

/// Ghi ảnh chụp + thêm đoạn trong cùng một lần khoá: gói tin của luồng mạng chờ tới khi đoạn mới có đủ nền.
pub fn push(rec: StudioRecorder, snapshot: impl FnOnce(&StudioRecorder)) {
    let mut s = state();
    snapshot(&rec);
    s.segs.push(Seg { rec, started: Instant::now() });
}

/// F7: lưu đoạn cũ nhất (đã chạy lâu nhất, 30–60 giây) thành `recordings/Rewind_<giờ>.mcpr`. Trả về đường dẫn + số
/// giây trong bản ghi; đóng file + đổi tên chạy trên luồng nền. Đoạn còn lại tiếp tục ghi, game bắt đầu đoạn mới.
pub fn save() -> Option<(PathBuf, u64)> {
    let seg = {
        let mut s = state();
        if s.segs.is_empty() {
            return None;
        }
        s.segs.remove(0)
    };
    let secs = seg.started.elapsed().as_secs();
    let dest = PathBuf::from("recordings").join(format!("Rewind_{}.mcpr", stamp()));
    let out = dest.clone();
    std::thread::Builder::new()
        .name("luna-rewind-save".into())
        .spawn(move || match seg.rec.stop() {
            Ok(path) => {
                if let Err(e) = std::fs::rename(&path, &out) {
                    log::warn!("LunaClient Rewind: không đổi tên {} → {}: {e}", path.display(), out.display());
                }
            }
            Err(e) => log::warn!("LunaClient Rewind: lưu bản ghi lỗi: {e}"),
        })
        .ok()?;
    Some((dest, secs))
}

/// Giờ máy: `20261128-213005`.
fn stamp() -> String {
    chrono::Local::now().format("%Y%m%d-%H%M%S").to_string()
}

/// Dừng + xoá các đoạn trên luồng nền.
fn drop_segs(segs: Vec<Seg>) {
    if segs.is_empty() {
        return;
    }
    let _ = std::thread::Builder::new().name("luna-rewind-drop".into()).spawn(move || {
        for g in segs {
            match g.rec.stop() {
                Ok(path) => remove(&path),
                Err(e) => log::debug!("LunaClient Rewind: dừng đoạn lỗi: {e}"),
            }
        }
    });
}

fn remove(path: &Path) {
    if let Err(e) = std::fs::remove_file(path) {
        log::debug!("LunaClient Rewind: không xoá {}: {e}", path.display());
    }
}

/// Bộ ghi Luna cắm vào khe ghi của kết nối: chuyển gói tin cho mọi đoạn đang ghi.
pub struct Handle;

impl PacketRecorder for Handle {
    fn is_active(&self) -> bool {
        true
    }
    fn received(&self, packet: &play::Clientbound, id: i32, payload: &[u8]) {
        for g in &state().segs {
            PacketRecorder::received(&g.rec, packet, id, payload);
        }
    }
    fn record_packet(&self, id: i32, payload: &[u8]) {
        for g in &state().segs {
            g.rec.record_packet(id, payload);
        }
    }
    fn status(&self) -> RecorderStatus {
        let s = state();
        match s.segs.first() {
            Some(g) => g.rec.status(),
            None => RecorderStatus {
                active: true,
                path: temp_dir(),
                elapsed: Duration::ZERO,
                packet_count: 0,
                bytes_written: 0,
                error: None,
            },
        }
    }
    /// Gỡ khỏi kết nối (tắt Rewind, hoặc `studio record stop`): bỏ mọi đoạn. Không có bản ghi để trả.
    fn stop(self: Box<Self>) -> std::io::Result<PathBuf> {
        reset();
        Err(std::io::Error::other("Rewind của LunaClient không giữ bản ghi khi tắt (bấm F7 để lưu)"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    #[test]
    fn ke_hoach_doan_so_le() {
        // Chưa có đoạn → cần đoạn mới.
        assert_eq!(plan(true, &[]), (0, true));
        // Một đoạn 10 giây → chưa cần.
        assert_eq!(plan(true, &[s(10)]), (0, false));
        // Một đoạn 30 giây → cần đoạn thứ hai.
        assert_eq!(plan(true, &[s(30)]), (0, true));
        // Hai đoạn 45 + 15 → giữ nguyên.
        assert_eq!(plan(true, &[s(45), s(15)]), (0, false));
        // Đoạn cũ hết hạn 60 giây, đoạn kia 30 → bỏ đoạn cũ, cần đoạn mới.
        assert_eq!(plan(true, &[s(60), s(30)]), (1, true));
        // Chưa cắm thì không bắt đầu đoạn.
        assert_eq!(plan(false, &[]), (0, false));
    }
}
