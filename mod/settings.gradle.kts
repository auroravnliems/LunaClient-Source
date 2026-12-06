pluginManagement {
    repositories {
        mavenCentral()
        gradlePluginPortal()
        maven("https://maven.fabricmc.net/")
        maven("https://maven.kikugie.dev/releases") { name = "KikuGie Releases" }
    }
}

plugins {
    // Một mã nguồn, build riêng cho từng nhóm bản Minecraft (chú thích `//? if >=1.21.6 {` trong mã).
    id("dev.kikugie.stonecutter") version "0.9.8"
    // Tự chọn loom có remap (bản bị làm rối tên, ≤1.21.11) hoặc không remap (26.1+).
    id("dev.kikugie.loom-back-compat") version "0.4.2"
    id("org.gradle.toolchains.foojay-resolver-convention") version "1.0.0"
}

stonecutter {
    create(rootProject) {
        // Mỗi mục = một jar; dải bản game chạy được ghi ở stonecutter.properties.toml (mod.mc_compat).
        versions("1.21.1", "1.21.3", "1.21.4", "1.21.5", "1.21.8", "1.21.10", "1.21.11", "26.1.2", "26.2", "26.3")
        vcsVersion = "1.21.11"
    }
}

// Ảnh, font, chữ dùng chung mọi bản game: một jar riêng để bộ cài không chứa 10 bản sao.
include("assets")

rootProject.name = "lunaclient-mod"
