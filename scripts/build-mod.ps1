# Build mod giao diện trong game (mod/, Fabric + Stonecutter) cho mọi bản Minecraft trong mod/settings.gradle.kts,
# rồi chép jar vào lõi launcher để nhúng (crates/luna-core/assets/mod/: lunaclient-<bản>.jar + lunaclient-assets.jar).
# Cách dùng (tại thư mục project):  .\scripts\build-mod.ps1
# Thêm bản game mới: thêm vào settings.gradle.kts + stonecutter.properties.toml, rồi thêm mục BUILDS trong ingame.rs.
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$jdk25 = Join-Path $env:USERPROFILE ".jdks\temurin-25.0.4.1"   # Gradle/Loom cần Java 25 (bản 26.x biên dịch bằng Java 25)
if (-not (Test-Path $jdk25)) { throw "Thiếu JDK 25 tại $jdk25" }
$env:JAVA_HOME = $jdk25

$all = Join-Path $root "mod\build\libs\all"
if (Test-Path $all) { Remove-Item $all -Recurse -Force }
Push-Location (Join-Path $root "mod")
try {
    # --no-daemon: daemon Gradle giữ ống output làm lệnh gọi script (bash `| tail`) treo.
    .\gradlew.bat buildAndCollect :assets:jar --console=plain --no-daemon
    if ($LASTEXITCODE -ne 0) { throw "Build mod thất bại" }
} finally { Pop-Location }

$dst = Join-Path $root "crates\luna-core\assets\mod"
New-Item -ItemType Directory -Force $dst | Out-Null
Get-ChildItem $dst -Filter *.jar | Remove-Item -Force
Copy-Item (Join-Path $all "*.jar") $dst
$version = (Select-String -Path (Join-Path $root "mod\stonecutter.properties.toml") -Pattern '^mod.version = "(.+)"$').Matches[0].Groups[1].Value
Copy-Item (Join-Path $root "mod\assets\build\libs\lunaclient-assets-$version.jar") (Join-Path $dst "lunaclient-assets.jar")
Get-ChildItem $dst -Filter *.jar | ForEach-Object { Write-Host ("{0,-28} {1,8:N0} KB" -f $_.Name, ($_.Length / 1KB)) }
Write-Host "Đã chép jar mod vào $dst" -ForegroundColor Green
