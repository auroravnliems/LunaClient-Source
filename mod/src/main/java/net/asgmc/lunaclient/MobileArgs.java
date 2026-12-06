package net.asgmc.lunaclient;

import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.nio.file.Files;
import java.security.MessageDigest;
import java.util.Map;
import java.util.function.Function;

/**
 * Tham số JVM mà app LunaClient Android (fork Amethyst) LUÔN tự thêm khi mở game — {@link AntiCheat} cho qua đúng
 * những tham số này, mọi agent / bootclasspath khác vẫn bị chặn như trên máy tính.
 *
 * <p>Amethyst thêm: {@code -javaagent:.../caciocavallo17/cacio-tta-1.18-SNAPSHOT.jar} (AWT trên Android),
 * {@code -javaagent:.../MioLibPatcher/MioLibPatcher.jar} (vá tương thích LWJGL), tuỳ chọn
 * {@code -javaagent:.../arc_dns_injector/arc_dns_injector.jar=...} (cape Arc) và
 * {@code -Xbootclasspath/a:<các jar trong caciocavallo17>} (xem {@code Tools.java} / {@code JREUtils.java} của repo
 * LunaClient-Android). Chỉ nhận khi tệp nằm trong thư mục của app và SHA-256 khớp đúng bản đóng trong APK
 * ({@code app_pojavlauncher/src/main/assets/components}) — đổi tên tệp gian lận thành tên này không qua được.
 *
 * <p>Cập nhật Amethyst làm đổi các jar này → phải cập nhật bảng {@link #TRUSTED} (lệnh {@code sha256sum} trên thư mục
 * assets/components), nếu không game có mod sẽ bị chặn khởi động trên điện thoại.
 */
final class MobileArgs {
    private MobileArgs() {}

    /** Thư mục của app LunaClient Android phải có trong đường dẫn (dữ liệu app hoặc /sdcard/Android/data/...). */
    static final String APP_DIR = "/net.asgmc.lunaclient.android/";

    /** Tên tệp → SHA-256 của bản đóng trong APK LunaClient Android 1.0.0. */
    static final Map<String, String> TRUSTED = Map.of(
            "cacio-tta-1.18-SNAPSHOT.jar", "0e7ffac3e7245e6894547080b1da9e9a6c8ec953c103813e24ab8be478d5c504",
            "cacio-shared-1.18-SNAPSHOT.jar", "4dcbf69d8d70b27c9cb2f88dcea6f94b6eeb6d89c7282bf72d449e91fc61e63f",
            "MioLibPatcher.jar", "930d079a3e9ee09ba7cf8c021024431b6fb578fe367392e81a8f4bd009ef3312",
            "arc_dns_injector.jar", "f89fb3c16c9b0c55421f96f57258298b6dc5553bfa45822fc74021f767dab8f5");

    private static final String AGENT = "-javaagent:";
    private static final String BOOT_APPEND = "-Xbootclasspath/a:";

    /**
     * {@code true} nếu {@code arg} là tham số do app Android tự thêm và mọi jar trong đó đều đúng bản gốc.
     * {@code hasher} trả SHA-256 dạng hex chữ thường, hoặc {@code null} nếu không đọc được tệp.
     */
    static boolean isLauncherArg(String arg, Function<File, String> hasher) {
        if (arg.startsWith(AGENT)) {
            String spec = arg.substring(AGENT.length());
            int eq = spec.indexOf('=');
            return trusted(eq >= 0 ? spec.substring(0, eq) : spec, hasher);
        }
        if (arg.startsWith(BOOT_APPEND)) {
            String[] entries = arg.substring(BOOT_APPEND.length()).split(":");
            boolean any = false;
            for (String entry : entries) {
                if (entry.isEmpty()) {
                    continue;
                }
                if (!trusted(entry, hasher)) {
                    return false;
                }
                any = true;
            }
            return any;
        }
        return false;
    }

    private static boolean trusted(String path, Function<File, String> hasher) {
        if (!path.contains(APP_DIR)) {
            return false;
        }
        File file = new File(path);
        String expected = TRUSTED.get(file.getName());
        if (expected == null || !file.isFile()) {
            return false;
        }
        return expected.equals(hasher.apply(file));
    }

    /** SHA-256 hex chữ thường của tệp, {@code null} nếu lỗi đọc. */
    static String sha256(File file) {
        try (InputStream in = Files.newInputStream(file.toPath())) {
            MessageDigest md = MessageDigest.getInstance("SHA-256");
            byte[] buf = new byte[64 * 1024];
            int n;
            while ((n = in.read(buf)) > 0) {
                md.update(buf, 0, n);
            }
            StringBuilder hex = new StringBuilder(64);
            for (byte b : md.digest()) {
                hex.append(Character.forDigit((b >> 4) & 0xF, 16)).append(Character.forDigit(b & 0xF, 16));
            }
            return hex.toString();
        } catch (IOException | java.security.NoSuchAlgorithmException e) {
            return null;
        }
    }
}
