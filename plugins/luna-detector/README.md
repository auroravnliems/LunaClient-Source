# LunaClientDetector

Plugin cho server Minecraft (Paper, chạy được cả Folia) giúp **nhận ra người chơi đang dùng LunaClient / TachyonClient**,
kèm placeholder PlaceholderAPI để bạn đặt biểu tượng cạnh tên, viết script giftcode, bảng tin, v.v.

- Phiên bản Minecraft: 1.21+ (Paper / Folia). PlaceholderAPI là tuỳ chọn nhưng nên có.
- Quyền quản trị: `lunaclient.admin` (mặc định chỉ op).

---

## 1. Cài đặt

1. Chép `LunaClientDetector-1.0.0.jar` vào thư mục `plugins/` rồi khởi động lại server.
2. (Khuyên dùng) Cài thêm **PlaceholderAPI**. Khi thấy dòng
   `Đã đăng ký placeholder PlaceholderAPI` trong console là xong.
3. Mở `plugins/LunaClientDetector/config.yml` để chỉnh nếu cần (xem mục 6). Gõ `/lunaclient reload` để áp dụng.
4. Muốn mọi người (kể cả người không dùng client) thấy được biểu tượng logo: xem mục 5.

Chạy sau **Velocity**: cài plugin này trên **từng server con** (Paper/Folia). Velocity tự chuyển tiếp kênh của client
nên không cần cài gì trên proxy. Người chơi chuyển server thì được nhận diện lại ở server mới.

## 2. Plugin nhận ra người dùng client bằng cách nào?

Có 3 nguồn, mỗi nguồn bật/tắt được trong `config.yml`. Chỉ cần **một** nguồn báo là người đó được tính là đang dùng client:

| Nguồn | Ý nghĩa | Có phiên bản không |
|---|---|---|
| `hello` | Client tự gửi gói giới thiệu (tên client, phiên bản, bản Minecraft) khi vào server | Có |
| `channel` | Client có đăng ký kênh `lunaclient:hello` | Không |
| `badge` | Dịch vụ huy hiệu `luna-badge.asgmc.net` báo người đó đang mở client (hỏi mỗi 30 giây) | Không |

Muốn chặt hơn thì đặt `require-hello: true` (chỉ tin gói hello).
Lệnh `/lunaclient check <tên>` cho biết từng nguồn đang báo gì, rất tiện để kiểm tra.

## 3. Placeholder

Identifier là `lunaclient`. Người chơi đã thoát server thì trả về `false` hoặc rỗng.

| Placeholder | Kết quả |
|---|---|
| `%lunaclient_using%` | `true` nếu đang dùng client, ngược lại `false` |
| `%lunaclient_icon%` | Biểu tượng nếu người đó dùng client, ngược lại rỗng |
| `%lunaclient_icon_always%` | Luôn trả biểu tượng (để đặt cố định trong bảng tin, scoreboard...) |
| `%lunaclient_brand%` | `LunaClient` / `TachyonClient`, hoặc rỗng |
| `%lunaclient_version%` | Phiên bản client (chỉ có khi nguồn hello hoạt động) |
| `%lunaclient_mc%` | Phiên bản Minecraft mà client báo |
| `%lunaclient_count%` | Số người đang online dùng client |
| `%lunaclient_source%` | Nguồn đang tính: `hello`, `channel` hoặc `badge` |
| `%rel_lunaclient_icon%` | Placeholder "quan hệ" (người xem + người được xem), xem bên dưới |

**Về `%rel_lunaclient_icon%`**: trả biểu tượng của *người thứ hai* nếu họ dùng client. Nếu *người xem* cũng dùng client thì hiện
glyph logo (`icon.text`), còn không thì hiện chữ thay thế (`icon.fallback`) để khỏi thấy ô vuông lạ. Plugin hiển thị
(tab, tên trên đầu...) phải hỗ trợ placeholder quan hệ của PlaceholderAPI thì mới dùng được.

Hai chuỗi `true`/`false` của `%lunaclient_using%` đổi được ở mục `placeholders` trong config, nhưng nên để nguyên để script đơn giản.

## 4. Ví dụ script giftcode

> Phát hiện dựa vào thông tin do client tự gửi, nên **người rành kỹ thuật có thể giả mạo**. Giftcode nên **giới hạn 1 lần/tài khoản**
> và đừng cho phần thưởng quá lớn.

### Skript (cần thêm addon skript-placeholders)

Cú pháp lấy giá trị placeholder của addon (đã đối chiếu với wiki của skript-placeholders; tên placeholder **không** có dấu `%`):

```skript
command /giftcode:
    trigger:
        if the value of the placeholder "lunaclient_using" for player is "true":
            if {giftcode::luna::%uuid of player%} is not set:
                set {giftcode::luna::%uuid of player%} to true
                give 1 diamond to player
                send "&aCảm ơn bạn đã dùng LunaClient! Đã nhận quà." to player
            else:
                send "&cBạn đã nhận quà này rồi." to player
        else:
            send "&cBạn cần đăng nhập bằng LunaClient để nhận quà này." to player
```

Nếu muốn chèn placeholder vào giữa một câu, addon dùng dấu `%%` đôi, ví dụ:
`send placeholders "Client của bạn: %%lunaclient_brand%% %%lunaclient_version%%" for player`.

Muốn phản ứng **ngay lúc người chơi mở client** mà không cần gõ lệnh: dùng sự kiện `LunaClientDetectEvent`
(xem mục 7). Với Skript cần addon skript-reflect để bắt sự kiện Bukkit tuỳ ý.

### Dạng điều kiện chung (plugin nào cũng có)

Hầu hết plugin hỗ trợ "điều kiện placeholder" (DeluxeMenus, ChatInjector, ConditionalEvents, shop/quest...). Công thức luôn là:

```
Điều kiện:  %lunaclient_using%  bằng  true
```

Ví dụ DeluxeMenus (`view_requirement`):

```yaml
view_requirement:
  requirements:
    dung_luna:
      type: string equals
      input: "%lunaclient_using%"
      output: "true"
```

Ví dụ tiền tố tab/chat: `%lunaclient_icon% &f%player_name%` — người dùng client sẽ có logo đứng trước tên.

## 5. Để mọi người thấy được biểu tượng logo

Ký tự logo là **U+E7C1**. Người dùng client tự thấy hình mặt trăng, còn người khác sẽ thấy ô vuông trừ khi server gửi resource pack có font chứa ký tự đó.

1. Gõ `/lunaclient pack` — plugin xuất ra `plugins/LunaClientDetector/resourcepack/` gồm:
   - `pack.mcmeta`, `assets/minecraft/font/default.json`, `assets/lunaclient_icon/textures/font/icon.png` (pack mẫu)
   - `nexo-glyph.yml` (glyph cho Nexo)
   - và file `LunaClientIcon-resourcepack.zip` (zip sẵn của pack mẫu).
2. **Cách A — gộp vào resource pack của server**: chép phần `assets/` vào pack hiện có. Nếu pack đã có
   `assets/minecraft/font/default.json` thì **thêm** đoạn provider bitmap vào mảng `providers` có sẵn, đừng ghi đè cả file.
3. **Cách B — dùng Nexo**: chép `icon.png` vào pack của Nexo, chép `nexo-glyph.yml` vào `plugins/Nexo/glyphs/` rồi `/nexo reload all`.
   Giữ nguyên `char: ""`. Nếu Nexo báo không tìm thấy texture, chỉnh lại đường dẫn `texture` theo nơi bạn đặt ảnh.
4. Với pack mẫu độc lập, có thể dùng `LunaClientIcon-resourcepack.zip` làm resource pack riêng (host file lên web rồi đặt trong `server.properties`).

Người không tải được pack sẽ không thấy logo; dùng `%rel_lunaclient_icon%` để họ thấy chữ thay thế `☾` thay vì ô vuông.

## 6. Cấu hình nhanh

File `plugins/LunaClientDetector/config.yml` (mỗi mục đều có chú thích tiếng Việt):

- `sources.hello / channel / badge`: bật tắt từng nguồn.
- `require-hello`: chỉ tin gói hello.
- `badge-api`: địa chỉ, chu kỳ hỏi (mặc định 30 giây), thời gian chờ (8 giây). Việc hỏi chạy bất đồng bộ, không làm giật server.
  Nếu dịch vụ sập, plugin giữ nguyên trạng thái cũ và chỉ ghi cảnh báo tối đa 10 phút/lần.
- `icon.text / fallback / not-using / plain`: biểu tượng, hỗ trợ mã màu `&a` và màu hex `&#RRGGBB`.
- `placeholders.true / false`: chuỗi trả về của `%lunaclient_using%`.
- `messages`: toàn bộ thông báo của lệnh.
- `debug: true`: ghi log chẩn đoán khi cần dò lỗi.

## 7. Lệnh, quyền và API

| Lệnh | Tác dụng |
|---|---|
| `/lunaclient list` (hoặc `/lcd list`) | Ai đang dùng client, nguồn, phiên bản |
| `/lunaclient check <tên>` | Chi tiết từng nguồn của một người chơi |
| `/lunaclient reload` | Tải lại config |
| `/lunaclient pack` | Xuất resource pack mẫu |

Quyền: `lunaclient.admin` (mặc định op).

**Cho lập trình viên plugin khác**

```java
LunaClientAPI.isUsing(player);          // boolean
LunaClientAPI.isUsing(uuid);
LunaClientAPI.info(uuid);               // Optional<ClientInfo>: brand, version, mc, source, since
```

Sự kiện Bukkit `net.asgmc.lunadetector.LunaClientDetectEvent` (`getPlayer()`, `getInfo()`) bắn khi lần đầu phát hiện trong phiên.
Trên Folia nó chạy trên luồng của người chơi nên dùng `player.getScheduler()` bình thường.

## 8. Giao thức client (tham khảo)

- Client đăng ký kênh plugin `lunaclient:hello`; khi vào server (và mỗi lần chuyển server) gửi gói trên kênh đó.
- Payload: chuỗi JSON UTF-8 ghi kiểu VarInt độ dài + byte UTF-8, ví dụ
  `{"brand":"luna","brandName":"LunaClient","version":"0.3.1","mc":"1.21.11"}`, tối đa 2 KB.
- Payload lỗi vẫn được tính là dùng client nhưng không có thông tin phiên bản.
- Dịch vụ huy hiệu: `POST /v1/lookup` với `{"uuids":[...]}` (tối đa 500 UUID/lần) trả `{"users":[{"uuid":"...","cape":"..."}]}`.

## 9. Build từ mã nguồn

```
./gradlew build
```

Jar nằm ở `build/libs/`. Cần JDK 21 trở lên. Script `tools/make_icon.py` (Python + Pillow) tạo lại `icon.png` từ ảnh `badge.png` của mod.
