# LunaClient

Launcher Minecraft Java (Rust + Tauri 2, giao diện Next.js) cho cộng đồng Luna Network, kèm mod giao diện trong game
(Fabric, `mod/`) và bản Horizon riêng (`horizon/`, fork LGPL-3.0 của Horizon).

- Tải bản cài: https://luna.asgmc.net (hoặc mục Releases của repo này).
- Build tự động Windows / Linux / macOS: `.github/workflows/build.yml` (launcher) và `.github/workflows/horizon.yml`
  (Horizon bản Luna) — Actions → Run workflow.

## Cấu trúc

| Thư mục | Nội dung |
|---|---|
| `crates/luna-core` | Lõi Rust: tải game, Java, loader, tài khoản, mod, Horizon |
| `src-tauri` | Ứng dụng Tauri |
| `src`, `public` | Giao diện Next.js |
| `mod` | Mod Fabric (Stonecutter, nhiều bản Minecraft) |
| `services/badge-api` | Máy chủ huy hiệu / cape / cosmetics |
| `plugins` | Plugin Paper nhận diện client, plugin Blockbench đăng cosmetic |
| `horizon` | Horizon (client Minecraft viết bằng Rust) bản LunaClient — **LGPL-3.0** (xem `horizon/LICENSE`) |

## Build trên máy

```
npm ci
npx tauri build
```

Windows dùng toolchain MSVC (`rust-toolchain.toml`). Trên Linux/macOS đặt `RUSTUP_TOOLCHAIN=1.99.1` và
`CARGO_TARGET_DIR=target` (xem workflow).

## Bản quyền

- Thư mục `horizon/`: LGPL-3.0 như dự án Horizon gốc (`horizon/LICENSE`, `horizon/THIRD_PARTY_NOTICES.md`); thay đổi của
  LunaClient đánh dấu `// LUNA:` và nằm chủ yếu ở `horizon/crates/horizon-client/src/luna/`.
- Mã nguồn còn lại: © LunaMC. Chưa chọn giấy phép mã nguồn mở — mọi quyền được bảo lưu cho tới khi có tệp LICENSE.
- **Hình ảnh, biểu tượng, nhân vật Aurora, cape, phông chữ tuỳ biến** trong `mod/assets`, `public`, `branding`,
  `crates/luna-core/assets`: © LunaMC / tác giả gốc, **không được dùng lại** ngoài LunaClient.
- Minecraft là thương hiệu của Mojang AB; LunaClient không liên kết với Mojang hay Microsoft.
