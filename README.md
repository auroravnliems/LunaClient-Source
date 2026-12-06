# LunaClient

Launcher Minecraft: Java Edition của cộng đồng **Luna Network**. Bộ gồm ba phần:

- **Launcher** viết bằng Rust + Tauri 2, giao diện Next.js. Chạy trên Windows, Linux và macOS.
- **Mod LunaClient** (Fabric) cho phần giao diện và tính năng trong game, hỗ trợ nhiều bản Minecraft.
- **Horizon bản Luna**: client Minecraft viết lại bằng Rust (fork LGPL-3.0 của dự án Horizon), chạy được từ launcher.

Tải bản cài chính thức: **https://luna.asgmc.net**

> Đây là bản mã nguồn công khai. Máy chủ dịch vụ (huy hiệu, cosmetics, tài khoản), script phát hành và khoá ký
> **không** nằm trong repo này (xem [Phần không có trong repo](#phần-không-có-trong-repo)).

---

## Mục lục

- [Tính năng](#tính-năng)
- [Cấu trúc thư mục](#cấu-trúc-thư-mục)
- [Yêu cầu để build](#yêu-cầu-để-build)
- [Build launcher](#build-launcher)
- [Build mod Fabric](#build-mod-fabric)
- [Build Horizon bản Luna](#build-horizon-bản-luna)
- [Build tự động bằng GitHub Actions](#build-tự-động-bằng-github-actions)
- [Plugin Blockbench](#plugin-blockbench)
- [Phần không có trong repo](#phần-không-có-trong-repo)
- [Báo lỗi và đóng góp](#báo-lỗi-và-đóng-góp)
- [Bản quyền](#bản-quyền)

---

## Tính năng

### Launcher

- **Instance (bản cài riêng)**: chọn bản Minecraft và mod loader **Fabric, Quilt, Forge, NeoForge**. Mỗi instance có
  thư mục, mod và cài đặt riêng.
- **Tự lo Java**: tự tải và chọn đúng bản Java cho từng bản Minecraft, không cần cài tay.
- **Tài khoản**: đăng nhập Microsoft. Có chế độ offline nhưng chỉ dùng được khi máy đã có tài khoản sở hữu game.
  Token được mã hoá trước khi ghi xuống đĩa (Windows dùng DPAPI, Linux/macOS dùng AES-256-GCM với khoá riêng của máy).
- **Nội dung**: tìm và cài mod, resource pack, shader từ **Modrinth** và **CurseForge**; cài modpack `.mrpack`.
- **Nhập từ launcher khác**: Minecraft Launcher chính thức, CurseForge, Prism / PolyMC / MultiMC, Modrinth App,
  TLauncher, Lunar Client, Feather, LabyMod, Technic và một số launcher khác. Mức hỗ trợ từng launcher ghi ở đầu tệp
  `crates/luna-core/src/import/sources.rs`.
- **Bảo vệ người chơi** (đều quét tĩnh, không chạy code của mod):
  - *Quét mã độc*: dò các mẫu đã biết như fractureiser, trộm token Discord/trình duyệt/launcher, tự khởi động cùng
    Windows, jar lồng nhau. Tắt được trong Cài đặt.
  - *Chống client gian lận*: mod hack đã biết bị chuyển vào `quarantine/cheats/` trước mỗi lần chơi. Freecam được phép.
  - *ModGuard*: tự tắt các mod đã biết gây treo hoặc làm chậm game. Người chơi bật lại được.
- **Máy chủ**: danh sách server, xem trạng thái, vào thẳng server.
- **Tủ đồ**: xem và mặc cape/cosmetics, có khung xem 3D.
- **Discord Rich Presence**: hiện hoạt động của launcher và server đang chơi.
- **Giao diện**: nhiều chủ đề (Simple, Cute, Synth 80), chế độ sáng/tối, Giao diện nhẹ cho máy yếu, tự co giãn theo cửa sổ.
- **Tin tức và tự cập nhật** qua Tauri updater (chỉ bản cài chính thức có chữ ký cập nhật).

### Mod LunaClient (Fabric)

Hỗ trợ Minecraft **1.21.1, 1.21.3, 1.21.4, 1.21.5, 1.21.8, 1.21.10, 1.21.11, 26.1.2, 26.2, 26.3** bằng
[Stonecutter](https://stonecutter.kikugie.dev/).

- Menu mod (Right Shift), màn hình chính và màn hình tải mang giao diện LunaClient.
- HUD kéo thả với nhiều ô thông tin.
- Bản đồ nhỏ (minimap) và điểm đánh dấu (waypoints).
- Số liệu PvP lấy từ gói tin server gửi về (combo, khoảng cách đánh, số Totem đối thủ đã nổ), màu khi đánh trúng.
  Mod không gửi thêm gì lên server.
- Tối ưu: giảm chi tiết theo khoảng cách và tự co khi tụt FPS; tối ưu thực thể (nội thất, cây trồng của plugin).
- Xem trước hộp shulker, tooltip mở rộng, skin 3D.
- **Rewind**: giữ khoảng 30 giây vừa chơi trong RAM. Bấm phím là lưu lại và mở trình xem lại ngay trong game.
- Radio và điều khiển nhạc đang phát trên máy (cần mở game qua launcher).
- Hiển thị cape và cosmetics của người chơi khác dùng LunaClient.
- Resource pack kèm theo: màu ánh phù phép, bầu trời Luna. Hoạ tiết đều tự vẽ, không chép ảnh của game.

### Horizon bản Luna

Fork của Horizon (client Minecraft viết bằng Rust, đồ hoạ wgpu). Phần LunaClient thêm vào nằm chủ yếu ở
`horizon/crates/horizon-client/src/luna/`:

- Menu mod Right Shift và HUD giống bản Java.
- Zoom, freelook, cape HD, cosmetics mô hình 3D.
- Màn hình chính, màn hình tải và chủ đề theo launcher.
- Rewind, bầu trời, motion blur, đếm Totem, Universal Viewer, World Atlas.

---

## Cấu trúc thư mục

| Thư mục | Nội dung |
|---|---|
| `crates/luna-core` | Lõi Rust của launcher: tải game, thư viện, assets, Java, mod loader, tài khoản, instance, nội dung (Modrinth/CurseForge/mrpack), nhập từ launcher khác, quét mã độc, chống gian lận, Discord, cosmetics, chạy Horizon |
| `src-tauri` | Ứng dụng Tauri 2: cửa sổ, lệnh gọi từ giao diện, cầu nối với mod, updater, cấu hình đóng gói (`tauri.conf.json`) |
| `src` | Giao diện Next.js / React / TypeScript (`views/` các trang, `components/` các thành phần, `app/` font và layout) |
| `public` | Ảnh và tài nguyên tĩnh của giao diện launcher |
| `branding` | Logo, biểu tượng, ảnh thương hiệu gốc |
| `mod` | Mod Fabric nhiều bản game (Gradle + Fabric Loom + Stonecutter). `mod/src` là mã Java, `mod/assets` là tài nguyên dùng chung |
| `horizon` | Horizon bản Luna, **LGPL-3.0** (xem `horizon/LICENSE`, `horizon/README.md`) |
| `plugins/blockbench` | Plugin Blockbench để gửi cosmetic tự làm lên LunaClient |
| `.github/workflows` | Build tự động launcher (`build.yml`) và Horizon (`horizon.yml`) |
| `ASSET_KIT.md` | Ghi chú cách bộ asset gốc được chọn lọc đưa vào mod và launcher |

---

## Yêu cầu để build

| Thành phần | Phiên bản |
|---|---|
| Rust | **1.99.1** (Windows: toolchain MSVC theo `rust-toolchain.toml`) |
| Node.js | **24** + npm |
| JDK (chỉ cho mod) | **25** (Gradle/Loom cần Java 25 để build các bản 26.x) |
| Windows | Visual Studio Build Tools (C++), WebView2 (có sẵn trên Windows 10/11) |
| Linux | `libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev libssl-dev patchelf` |
| macOS | Xcode Command Line Tools |

---

## Build launcher

```bash
npm ci
npm run app          # chạy thử (tauri dev, giao diện ở cổng 3000)
npm run bundle       # đóng gói (tauri build)
```

Gói ra nằm ở `target/release/bundle/` (Windows: `.exe` NSIS; Linux: `.deb`, `.rpm`, `.AppImage`; macOS: `.app`, `.dmg`).

- Muốn để thư mục build Rust (nặng vài GB) ở chỗ khác thì đặt `CARGO_TARGET_DIR`.
- Linux/macOS: đặt `RUSTUP_TOOLCHAIN=1.99.1` như trong `.github/workflows/build.yml`.
- Kiểm tra nhanh: `npm run typecheck` (TypeScript), `cargo test -p luna-core` (Rust).

Bản tự build **không có chữ ký cập nhật**, nên không nhận bản mới qua updater. Bản tự build cũng không kèm jar mod và
Horizon trong bộ cài.

---

## Build mod Fabric

```bash
cd mod
./gradlew build      # Windows: gradlew.bat build
```

Cần JDK 25 (đặt `JAVA_HOME`). Lệnh này build mọi bản game; jar của từng bản được gom vào `mod/build/libs/all/`.
Các tác vụ Stonecutter để chọn bản game khi phát triển: xem `mod/stonecutter.gradle.kts`.

---

## Build Horizon bản Luna

Xem `horizon/README.md` và `horizon/CONTRIBUTING.md`. Tóm tắt:

```bash
cd horizon
cargo build --release -p horizon-client
```

Đóng gói đủ bộ như bản phát hành dùng `cargo run --locked -p xtask -- package ...`; các bước cụ thể nằm trong
`.github/workflows/horizon.yml`. Repo **không** chứa file của Mojang (jar game, assets).

---

## Build tự động bằng GitHub Actions

- `build.yml`: build launcher cho Windows (NSIS), Linux (deb/rpm/AppImage), macOS arm64 + x64 (app/dmg, ký ad-hoc).
  Chạy tay qua **Actions → Run workflow**, hoặc đẩy tag `v*` để tạo Release.
- `horizon.yml`: build Horizon bản Luna cho 4 nền tảng. Chạy khi có thay đổi trong `horizon/` hoặc khi đẩy tag
  `horizon-*`. Lượt này khá nặng, bản macOS tốn nhiều phút Actions nhất.

Gói do CI build **không ký cập nhật**. Khoá ký chỉ nằm ở máy người phát hành.

---

## Plugin Blockbench

`plugins/blockbench/lunaclient_upload.js` giúp gửi cosmetic tự làm lên LunaClient.

1. Blockbench → **File → Plugins** → "Load Plugin from File" → chọn tệp trên.
2. Dựng mô hình như đang đặt trên người chơi (cổ ở toạ độ `0, 24, 0`, giống mẫu "Modded Entity").
3. **File → Export → "Đăng lên LunaClient"**. Lần đầu sẽ mở trình duyệt để đăng nhập Discord.

Yêu cầu: Box UV, chỉ khối lập phương, tối đa 512 khối, texture PNG tối đa 1024×1024. Vị trí đặt: đầu, lưng, vai, hông.
Mỗi tài khoản gửi tối đa 2 món mỗi tháng. Staff duyệt trong Discord trước khi món đồ xuất hiện trong game.

---

## Phần không có trong repo

Các phần sau được giữ riêng, có chủ đích:

- **Máy chủ dịch vụ** (huy hiệu, cape, cosmetics, tài khoản LunaClient, proxy CurseForge, tin tức). Launcher và mod chỉ
  gọi API công khai của máy chủ; địa chỉ nằm trong `crates/luna-core/src/brand.rs`.
- **Script phát hành và deploy** (ký rồi đưa bản cài, Horizon, tin tức, gói cosmetics lên máy chủ).
- **Khoá ký** cập nhật và manifest Horizon, khoá API (CurseForge, Discord).
- **Plugin nhận diện client** cho server Minecraft.

Vì vậy một số chú thích trong mã vẫn nhắc tới `services/badge-api/...` hoặc `scripts/...`. Đó chỉ là chú thích, không
ảnh hưởng việc build.

---

## Báo lỗi và đóng góp

- Báo lỗi: mở Issue, ghi rõ hệ điều hành, phiên bản LunaClient, bản Minecraft, các bước gây lỗi và log (nút Console
  trong launcher).
- Giao diện, log và tài liệu viết bằng **tiếng Việt**.
- Trước khi gửi Pull Request: `npm run typecheck`, `cargo test -p luna-core`, `cargo fmt` (theo `rustfmt.toml`).
- Sửa trong `horizon/` thì đánh dấu `// LUNA:` để dễ phân biệt với mã Horizon gốc.

---

## Bản quyền

- **`horizon/`**: LGPL-3.0 như dự án Horizon gốc (`horizon/LICENSE`, `horizon/THIRD_PARTY_NOTICES.md`). Thay đổi của
  LunaClient đánh dấu `// LUNA:` và nằm chủ yếu ở `horizon/crates/horizon-client/src/luna/`.
- **Mã nguồn còn lại**: © LunaMC. Chưa chọn giấy phép mã nguồn mở, mọi quyền được bảo lưu cho tới khi có tệp `LICENSE`.
- **Hình ảnh, biểu tượng, nhân vật Aurora, cape, phông chữ tuỳ biến** trong `mod/assets`, `public`, `branding`,
  `crates/luna-core/assets`: © LunaMC / tác giả gốc, **không được dùng lại** ngoài LunaClient.
- **Phông chữ** Be Vietnam Pro, DM Sans, Oxanium: SIL Open Font License (`src/app/fonts/LICENSE-*.txt`).
- Minecraft là thương hiệu của Mojang AB. LunaClient không liên kết với Mojang hay Microsoft.
