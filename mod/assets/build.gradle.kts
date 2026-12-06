// Jar tài nguyên dùng chung: textures/font/lang + font TTF, là một mod Fabric riêng (id lunaclient_assets).
plugins {
    java
}

version = rootProject.property("mod.version").toString()
base.archivesName = "lunaclient-assets"

tasks.processResources {
    inputs.property("version", project.version)
    filesMatching("fabric.mod.json") { expand("version" to project.version) }
}

tasks.jar {
    // Không có class: chỉ là kho ảnh, nén tối đa.
    entryCompression = ZipEntryCompression.DEFLATED
}
