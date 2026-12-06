package net.asgmc.lunadetector;

import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.util.List;
import java.util.zip.ZipEntry;
import java.util.zip.ZipOutputStream;

/** Xuất resource pack mẫu (nhúng trong jar) ra thư mục plugin. */
final class PackExporter {
    /** File thuộc về resource pack (nằm trong file zip). */
    private static final List<String> PACK_FILES = List.of(
            "pack.mcmeta",
            "assets/minecraft/font/default.json",
            "assets/lunaclient_icon/textures/font/icon.png");
    /** File đi kèm, không nằm trong zip. */
    private static final List<String> EXTRA_FILES = List.of("nexo-glyph.yml");

    static final String ZIP_NAME = "LunaClientIcon-resourcepack.zip";

    record Result(Path folder, Path zip, int fileCount) {
    }

    private PackExporter() {
    }

    static Result export(LunaClientDetectorPlugin plugin) throws IOException {
        Path folder = plugin.getDataFolder().toPath().resolve("resourcepack");
        Files.createDirectories(folder);
        int count = 0;
        for (String rel : PACK_FILES) {
            copy(plugin, rel, folder.resolve(rel));
            count++;
        }
        for (String rel : EXTRA_FILES) {
            copy(plugin, rel, folder.resolve(rel));
            count++;
        }
        Path zip = plugin.getDataFolder().toPath().resolve(ZIP_NAME);
        try (OutputStream out = Files.newOutputStream(zip); ZipOutputStream zos = new ZipOutputStream(out)) {
            for (String rel : PACK_FILES) {
                zos.putNextEntry(new ZipEntry(rel));
                Files.copy(folder.resolve(rel), zos);
                zos.closeEntry();
            }
        }
        return new Result(folder, zip, count);
    }

    private static void copy(LunaClientDetectorPlugin plugin, String rel, Path target) throws IOException {
        try (InputStream in = plugin.getResource("resourcepack/" + rel)) {
            if (in == null) {
                throw new IOException("thiếu file trong jar: resourcepack/" + rel);
            }
            Path parent = target.getParent();
            if (parent != null) {
                Files.createDirectories(parent);
            }
            Files.copy(in, target, StandardCopyOption.REPLACE_EXISTING);
        }
    }
}
