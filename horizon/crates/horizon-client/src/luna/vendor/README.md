# Mod cộng đồng gộp vào Horizon bản Luna

Mã hoặc ý tưởng lấy từ các mod Horizon mã nguồn mở dưới đây, viết lại thẳng vào fork (không còn là mixin/native mod
riêng). Mỗi thư mục giữ nguyên tệp `LICENSE` của tác giả.

| Mod | Tác giả | Giấy phép | Nguồn | Trong fork |
|---|---|---|---|---|
| Sunset 0.3.1 | WitherBlitz | MIT | https://github.com/WitherBlitz/Sunset | `vendor/sunset/` (bộ điều tiết worker, FPS nền), `horizon-threads/src/sunset_pool.rs` (cổng worker, ưu tiên luồng phụ trên Windows). Luôn chạy (mod tối ưu). |
| Rider HUD 0.1.0 | maliferen | MIT | https://github.com/maliferen/horizon-rider-hud | `vendor/mod.rs` (`rider_hud_on`, `rider_air_shift`) + `game.rs` (thanh đói khi cưỡi thú). Thẻ "Rider HUD". |
| More Chat History | ZiQu-dev (Mateusz Korniak) | MIT | https://github.com/ZiQu-dev/horizon-more-chat-history | `horizon-client-render/src/chat.rs`: giữ 16384 tin chat, 1000 lệnh đã gõ. Chưa có phần lưu chat giữa các phiên. |
| Universal Viewer 0.2.2 | Aiken1609 | MIT | https://github.com/Aiken1609/uni-viewer | crate `crates/luna-mod-universal-viewer` (nguyên bản, đăng ký trong `horizon-game` `luna_mods`), mixin `vanilla_map` viết tay ở `game/blocks/maps` (LUNA). |
| Status Effect Bars 1.0.0 | A5b84 (bản Horizon: sparticle) | LGPL-3.0-or-later | https://github.com/Sparticle62ops/horizon-status-effect-bars | `horizon-client-render/src/hud_overlays.rs` (`effect_slots`, `effect_bars`), `vendor/mod.rs` (`effect_bars_on`, `effect_max_durations`), `game/items/potions.rs`. Chỉ thanh trên HUD (chưa làm thanh trong túi đồ). Thẻ "Thanh hiệu ứng". |
| greenhouse (bản vá 0003) | sirrayi | MIT | https://github.com/5oscow/greenhouse | `horizon-client-render/src/gfx/cull.rs`: dùng lại bộ đệm đọc kết quả cull, không cấp phát mỗi khung. Bản vá 0002 bỏ: fork đã có sẵn cách tính tương tự. |

Đã xem, chưa gộp (29/11): Centered Crosshair (tác giả ghi phần vẽ lệch nửa px còn chờ API, chưa làm gì), uku's Armor HUD
(chưa vẽ gì), Map Preview (Universal Viewer đã có xem bản đồ), World Atlas (mod wasm, không liên kết thẳng được), Continuity
(LGPL, 16k dòng logic nhưng phần nối vào bộ dựng khối của engine còn trống — việc lớn riêng).
