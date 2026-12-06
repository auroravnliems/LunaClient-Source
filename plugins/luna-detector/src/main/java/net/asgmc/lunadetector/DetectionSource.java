package net.asgmc.lunadetector;

/**
 * Nguồn nào đã báo "người này đang dùng client". Thứ tự ưu tiên khi nhiều nguồn cùng báo:
 * {@link #HELLO} &gt; {@link #CHANNEL} &gt; {@link #BADGE}.
 */
public enum DetectionSource {
    /** Client tự gửi gói giới thiệu trên kênh {@code lunaclient:hello}. */
    HELLO("hello", "gói hello"),
    /** Client đã đăng ký kênh {@code lunaclient:hello}. */
    CHANNEL("channel", "đăng ký kênh"),
    /** Dịch vụ huy hiệu báo người này đang mở client. */
    BADGE("badge", "dịch vụ huy hiệu");

    private final String id;
    private final String tenTiengViet;

    DetectionSource(String id, String tenTiengViet) {
        this.id = id;
        this.tenTiengViet = tenTiengViet;
    }

    /** Mã ngắn dùng trong placeholder: hello / channel / badge. */
    public String id() {
        return id;
    }

    /** Tên tiếng Việt để hiển thị cho quản trị viên. */
    public String displayName() {
        return tenTiengViet;
    }
}
