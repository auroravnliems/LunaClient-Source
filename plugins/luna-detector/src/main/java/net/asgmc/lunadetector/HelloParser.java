package net.asgmc.lunadetector;

import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;

import java.nio.charset.StandardCharsets;
import java.util.Locale;

/**
 * Đọc gói hello do client gửi: JSON UTF-8 ghi theo kiểu {@code VarInt độ dài + byte UTF-8}
 * (giống {@code FriendlyByteBuf.writeUtf}). Đọc phòng thủ — lỗi ở đâu cũng không ném ngoại lệ:
 * <ol>
 *   <li>Thử đọc VarInt + chuỗi (độ dài phải khớp đúng số byte còn lại).</li>
 *   <li>Không được thì coi cả payload là chuỗi UTF-8.</li>
 *   <li>JSON lỗi thì vẫn coi là dùng client nhưng không có thông tin phiên bản.</li>
 * </ol>
 */
final class HelloParser {
    /** Giới hạn payload: lớn hơn thì bỏ qua hẳn. */
    static final int MAX_PAYLOAD = 2048;
    private static final int MAX_FIELD = 48;

    /** Kết quả đã làm sạch. Các trường rỗng nếu client không gửi. */
    record Hello(String brandId, String brandName, String version, String mc, boolean hasInfo) {
        /** Tên client để hiển thị; ưu tiên brandName, rồi suy từ brand, rồi dùng mặc định. */
        String resolveBrand(String defaultBrand) {
            if (!brandName.isEmpty()) {
                return brandName;
            }
            return switch (brandId.toLowerCase(Locale.ROOT)) {
                case "luna", "lunaclient" -> "LunaClient";
                case "tachyon", "tachyonclient" -> "TachyonClient";
                default -> defaultBrand;
            };
        }
    }

    private HelloParser() {
    }

    /** Trả về null nếu payload quá lớn (bỏ qua); ngược lại luôn có kết quả. */
    static Hello parse(byte[] payload) {
        if (payload == null || payload.length > MAX_PAYLOAD) {
            return null;
        }
        if (payload.length == 0) {
            return noInfo();
        }
        String viaVarInt = readVarIntString(payload);
        if (viaVarInt != null) {
            Hello h = fromJson(viaVarInt);
            if (h != null) {
                return h;
            }
        }
        Hello h = fromJson(new String(payload, StandardCharsets.UTF_8));
        return h != null ? h : noInfo();
    }

    private static Hello noInfo() {
        return new Hello("", "", "", "", false);
    }

    /** Đọc VarInt độ dài rồi chuỗi; trả null nếu không khớp đúng định dạng. */
    private static String readVarIntString(byte[] data) {
        int value = 0;
        int pos = 0;
        while (true) {
            if (pos >= data.length || pos >= 5) {
                return null;
            }
            byte b = data[pos];
            value |= (b & 0x7F) << (7 * pos);
            pos++;
            if ((b & 0x80) == 0) {
                break;
            }
        }
        if (value < 0 || value != data.length - pos) {
            return null;
        }
        return new String(data, pos, value, StandardCharsets.UTF_8);
    }

    private static Hello fromJson(String text) {
        try {
            JsonElement root = JsonParser.parseString(text.trim());
            if (!root.isJsonObject()) {
                return null;
            }
            JsonObject o = root.getAsJsonObject();
            String brand = field(o, "brand");
            String brandName = field(o, "brandName");
            String version = field(o, "version");
            String mc = field(o, "mc");
            return new Hello(brand, brandName, version, mc,
                    !(brand.isEmpty() && brandName.isEmpty() && version.isEmpty() && mc.isEmpty()));
        } catch (RuntimeException e) {
            return null;
        }
    }

    /** Lấy trường chuỗi; chỉ giữ chữ, số, khoảng trắng và . _ + - để không chèn được mã màu/ký tự lạ. */
    private static String field(JsonObject o, String key) {
        JsonElement e = o.get(key);
        if (e == null || !e.isJsonPrimitive()) {
            return "";
        }
        String s = e.getAsString();
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < s.length() && sb.length() < MAX_FIELD; i++) {
            char c = s.charAt(i);
            if (Character.isLetterOrDigit(c) || c == '.' || c == '_' || c == '+' || c == '-' || c == ' ') {
                sb.append(c);
            }
        }
        return sb.toString().trim();
    }
}
