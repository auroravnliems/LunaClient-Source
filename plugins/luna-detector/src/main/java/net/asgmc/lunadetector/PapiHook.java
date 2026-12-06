package net.asgmc.lunadetector;

/**
 * Tách riêng việc đăng ký PlaceholderAPI để lớp chính không phụ thuộc trực tiếp vào PAPI
 * (server không cài PAPI vẫn chạy bình thường). Chỉ được gọi khi PAPI đã bật.
 */
final class PapiHook {
    private PapiHook() {
    }

    /** Đăng ký expansion; trả về hàm huỷ đăng ký. */
    static Runnable register(LunaClientDetectorPlugin plugin, ClientRegistry registry) {
        LunaPlaceholders expansion = new LunaPlaceholders(plugin, registry);
        boolean ok = expansion.register();
        plugin.getLogger().info(ok
                ? "Đã đăng ký placeholder PlaceholderAPI (%lunaclient_*% và %rel_lunaclient_icon%)."
                : "Không đăng ký được placeholder PlaceholderAPI (có thể đã tồn tại expansion cùng tên).");
        return expansion::unregister;
    }
}
