plugins {
    java
}

group = "net.asgmc"
version = providers.gradleProperty("pluginVersion").get()

repositories {
    mavenCentral()
    maven("https://repo.papermc.io/repository/maven-public/")
    maven("https://repo.extendedclip.com/releases/")
}

dependencies {
    compileOnly("io.papermc.paper:paper-api:1.21.4-R0.1-SNAPSHOT")
    compileOnly("me.clip:placeholderapi:2.11.6")
}

java {
    toolchain { languageVersion = JavaLanguageVersion.of(21) }
}

tasks.withType<JavaCompile>().configureEach {
    options.encoding = "UTF-8"
    options.release = 21
}

tasks.processResources {
    // Nhúng resource pack mẫu vào jar để lệnh /lunaclient pack xuất ra được.
    from("resourcepack") { into("resourcepack") }
    // Chỉ thay ${version} trong plugin.yml (config.yml có thể chứa ký tự đặc biệt).
    filesMatching("plugin.yml") { expand("version" to project.version) }
    filteringCharset = "UTF-8"
}

tasks.jar {
    archiveBaseName = "LunaClientDetector"
}
