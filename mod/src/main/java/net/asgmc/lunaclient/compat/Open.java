package net.asgmc.lunaclient.compat;

import java.nio.file.Path;
import java.util.Locale;
import net.asgmc.lunaclient.LunaClientMod;

/**
 * Mở link / thư mục bằng ứng dụng mặc định của hệ điều hành (như Util.OS.openUri của game, nhưng 26.3 đã bỏ
 * hàm đó khi chuyển sang SDL) — dùng chung cho mọi bản.
 */
public final class Open {
    private Open() {}

    public static void uri(String uri) {
        if (uri == null || uri.isBlank()) {
            return;
        }
        String os = System.getProperty("os.name", "").toLowerCase(Locale.ROOT);
        String[] cmd = os.contains("win") ? new String[] {"rundll32", "url.dll,FileProtocolHandler", uri}
                : os.contains("mac") ? new String[] {"open", uri}
                : new String[] {"xdg-open", uri};
        try {
            new ProcessBuilder(cmd).start();
        } catch (Exception e) {
            LunaClientMod.LOGGER.warn("Không mở được {}", uri, e);
        }
    }

    public static void path(Path path) {
        uri(path.toUri().toString());
    }
}
