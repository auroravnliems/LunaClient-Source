// LUNA: Rewind của LunaClient (`horizon_client::luna::rewind`): mỗi khung cắm bộ ghi Luna vào kết nối + bắt đầu đoạn ghi
// so le (đoạn mới mở đầu bằng ảnh chụp thế giới như `studio record start`), F7 lưu ≥30 giây vừa chơi vào `recordings/`.
// Không chạy khi đang xem replay, khi người chơi tự ghi bằng Replay Studio (khe ghi bận) hoặc khi tắt thẻ Rewind.
use super::{Game, Screen};
use horizon_client::luna::{self, rewind};
use horizon_client::text::Text;
use std::cell::Cell;
use std::time::{Duration, Instant};
use winit::keyboard::KeyCode;

const SAVE_KEY: KeyCode = KeyCode::F7;
/// Tạo đoạn ghi lỗi (đĩa đầy, không ghi được thư mục) thì chờ chừng này mới thử lại — khỏi lặp lỗi mỗi khung.
const RETRY: Duration = Duration::from_secs(30);
/// Bán kính chunk của ảnh chụp mở đầu mỗi đoạn (13×13 chunk quanh người chơi: đủ cho cảnh vừa đánh, chụp nhanh).
const SNAPSHOT_RADIUS: i32 = 6;

thread_local! {
    static FAILED_AT: Cell<Option<Instant>> = const { Cell::new(None) };
}

impl Game<'_> {
    /// Mỗi khung (rẻ: một lần khoá + so thời gian).
    pub(super) fn luna_rewind_update(&mut self) {
        let serial = self.remote.as_ref().map_or(0, |r| r.session.serial());
        let want = serial != 0
            && self.player.is_some()
            && self.replay.driver.is_none()
            && luna::active().is_some()
            && rewind::on();
        if !want {
            if rewind::is_installed(serial)
                && let Some(r) = self.remote.as_ref()
            {
                // Handle::stop dọn các đoạn.
                let _ = r.session.stop_recording();
            }
            rewind::reset();
            return;
        }
        if FAILED_AT.get().is_some_and(|t| t.elapsed() < RETRY) {
            return;
        }
        let Some(r) = self.remote.as_ref() else {
            return;
        };
        let slot_free = !r.session.is_recording();
        match rewind::tick(serial, slot_free) {
            rewind::Need::Nothing => {}
            rewind::Need::Install => {
                r.session.start_recording(rewind::Handle, |_| {});
                rewind::installed(serial);
                self.luna_rewind_segment();
            }
            rewind::Need::NewSegment => self.luna_rewind_segment(),
        }
    }

    fn luna_rewind_segment(&mut self) {
        let Some(r) = self.remote.as_ref() else {
            return;
        };
        let server = if r.session.address.is_empty() { "local".to_owned() } else { r.session.address.clone() };
        let single = server == "local";
        match rewind::new_recorder(server, single) {
            Ok(rec) => {
                FAILED_AT.set(None);
                let started = Instant::now();
                let radius = SNAPSHOT_RADIUS.min(self.settings.render_distance.max(2) as i32);
                rewind::push(rec, |rec| self.dump_world_snapshot_within(rec, Some(radius)));
                log::info!("LunaClient Rewind: đoạn mới, chụp thế giới {} ms", started.elapsed().as_millis());
            }
            Err(e) => {
                log::warn!("LunaClient Rewind: không tạo được đoạn ghi: {e}");
                FAILED_AT.set(Some(Instant::now()));
            }
        }
    }

    /// F7 lúc đang chơi khi bật Rewind: lưu bản ghi. True = đã dùng phím.
    pub(super) fn luna_rewind_key(&mut self, raw: KeyCode) -> bool {
        if raw != SAVE_KEY || self.screen != Screen::Playing || luna::active().is_none() || !rewind::on() {
            return false;
        }
        let serial = self.remote.as_ref().map_or(0, |r| r.session.serial());
        let line = match rewind::is_installed(serial).then(rewind::save).flatten() {
            Some((path, secs)) => {
                // Đoạn vừa lưu rời khỏi vòng ghi → bắt đầu đoạn thay ngay.
                self.luna_rewind_segment();
                Text::colored("☾ ", 0xFF55FF).append(Text::colored(
                    format!(
                        "Đã lưu {secs} giây vừa chơi: {} — xem lại trong Replay Studio (Tuỳ chọn → Horizon Settings)",
                        path.display()
                    ),
                    0xAAAAAA,
                ))
            }
            None => Text::colored("☾ ", 0xFF55FF)
                .append(Text::colored("Rewind chưa ghi được gì (vừa vào thế giới hoặc đang tự ghi bằng Replay Studio)", 0xAAAAAA)),
        };
        self.chat_line(line);
        true
    }
}
