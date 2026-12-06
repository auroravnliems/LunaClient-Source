# Build bộ cài LunaClient (NSIS .exe) + chữ ký cập nhật, chép ra thư mục release/.
# Cách dùng (PowerShell, tại thư mục project):  .\scripts\build-installer.ps1
#
# Bộ cài MANG SẴN Horizon bản Luna (thư mục horizon/ cạnh LunaClient.exe): manifest + chữ ký + file nén exe Luna
# lấy từ thư mục dựng của publish-horizon-luna.ps1 (-HorizonDir). Dựng Horizon trước:
#     .\scripts\publish-horizon-luna.ps1 -Version nightly-<ngày>-<commit> -Mirror
# -NoHorizon: build không kèm Horizon (launcher tự tải khi chơi lần đầu như trước).
param(
  [switch]$NoHorizon,
  [string]$HorizonDir = "$env:LOCALAPPDATA\LunaClientBuild\horizon-luna"
)
$ErrorActionPreference = "Stop"
# Máy phát hành mặc định Rust bản GNU (rust-toolchain.toml chỉ ghi "stable") → thiếu dlltool; ép bản MSVC.
if (-not $env:RUSTUP_TOOLCHAIN) { $env:RUSTUP_TOOLCHAIN = "stable-x86_64-pc-windows-msvc" }
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root

# (Đã gỡ chế độ Arcana 28/11/2026.) Bản chép tạm ảnh Arcana cũ KHÔNG được lọt vào bộ cài.
if (Test-Path (Join-Path $root "public\__arcana_dev")) { throw "Xoá public\__arcana_dev trước khi build (ảnh Arcana riêng tư)" }

$keyFile = Join-Path $root ".keys\updater.key"
if (-not (Test-Path $keyFile)) { throw "Thiếu khoá ký cập nhật .keys\updater.key" }
$env:TAURI_SIGNING_PRIVATE_KEY = Get-Content $keyFile -Raw
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = ""

$version = (Get-Content "src-tauri\tauri.conf.json" -Raw | ConvertFrom-Json).version
# Ghi chú phát hành bắt buộc (hiện trong thông báo cập nhật + tab Tin tức): kiểm tra trước khi build cho đỡ mất công.
# PowerShell 5.1: ConvertFrom-Json trả cả mảng thành MỘT phần tử pipeline → gán biến trước rồi mới lọc.
$allNotes = Get-Content (Join-Path $root "release-notes.json") -Raw -Encoding UTF8 | ConvertFrom-Json
$rn = @($allNotes) | Where-Object { $_.version -eq $version } | Select-Object -First 1
if (-not $rn -or -not $rn.title -or -not $rn.items) {
  throw "release-notes.json chưa có ghi chú cho bản $version (version, date, title, items) — thêm rồi build lại."
}
$notes = (@($rn.title) + @($rn.items | ForEach-Object { "• $_" })) -join "`n"
# Bản im lặng ("silent": true): thông báo cập nhật không kèm nội dung, không lên Tin tức (publish-news.ps1 bỏ qua).
if ($rn.silent) {
  $notes = ""
  Write-Host "Bản $version là bản IM LẶNG: không ghi chú trong latest.json, không đăng lên Tin tức." -ForegroundColor Yellow
}
$out = Join-Path $root "release"
New-Item -ItemType Directory -Force $out | Out-Null
# Dấu Horizon đã nhét vào bộ cài (SHA-256 manifest) — publish-release.ps1 đối chiếu để đưa đúng bản đó lên máy chủ.
$bundledMark = Join-Path $out "horizon-bundled.txt"
Remove-Item $bundledMark -ErrorAction SilentlyContinue

$tauriArgs = @()
if (-not $NoHorizon) {
  $mf = Join-Path $HorizonDir "luna-horizon.json"
  if (-not (Test-Path $mf) -or -not (Test-Path "$mf.sig")) {
    throw "Chưa dựng Horizon bản Luna ở $HorizonDir — chạy publish-horizon-luna.ps1 (không -Upload) trước, hoặc build với -NoHorizon."
  }
  $hm = Get-Content $mf -Raw -Encoding UTF8 | ConvertFrom-Json
  $hc = $hm.clients.'horizon-windows-x64.zip'
  if (-not $hc) { throw "Manifest Horizon thiếu bản Windows" }
  $zipName = ($hc.url -split '/')[-1]
  if ($zipName -notmatch '^[A-Za-z0-9._-]+\.zip$') { throw "Tên file Horizon lạ: $zipName" }
  $zipPath = Join-Path $HorizonDir $zipName
  if (-not (Test-Path $zipPath)) { throw "Thiếu $zipPath" }
  $zipSha = (Get-FileHash $zipPath -Algorithm SHA256).Hash.ToLower()
  if ($zipSha -ne $hc.sha256.ToLower()) { throw "$zipName không khớp SHA-256 trong manifest — dựng lại Horizon." }
  # Cảnh báo nếu exe nén cũ hơn bản build --release của fork (dễ lỡ nhét bản fast).
  $relExe = "D:\Others\LunaHorizon-target\release\horizon-official.exe"
  if ((Test-Path $relExe) -and (Get-Item $relExe).LastWriteTime -gt (Get-Item $zipPath).LastWriteTime) {
    Write-Warning "Exe --release của fork mới hơn file nén Horizon đang dựng — chạy lại publish-horizon-luna.ps1?"
  }
  # Tauri nhận thêm cấu hình qua --config (gộp vào tauri.conf.json); đường dẫn tuyệt đối nên để ngoài repo.
  $res = [ordered]@{}
  $res[$mf] = "horizon/luna-horizon.json"
  $res["$mf.sig"] = "horizon/luna-horizon.json.sig"
  $res[$zipPath] = "horizon/$zipName"
  $conf = Join-Path $env:LOCALAPPDATA "LunaClientBuild\tauri.horizon.conf.json"
  [System.IO.File]::WriteAllText($conf, (@{ bundle = @{ resources = $res } } | ConvertTo-Json -Depth 5), (New-Object System.Text.UTF8Encoding $false))
  $tauriArgs = @("--config", $conf)
  $mfSha = (Get-FileHash $mf -Algorithm SHA256).Hash.ToLower()
  Write-Host "Kèm Horizon bản Luna $($hm.version) (fork $($hm.forkCommit.Substring(0, 10)), $([math]::Round($hc.size / 1MB, 1)) MB)" -ForegroundColor Cyan
}

Write-Host "Đang build LunaClient $version ..." -ForegroundColor Cyan
npx tauri build @tauriArgs
if ($LASTEXITCODE -ne 0) { throw "Build thất bại" }
if (-not $NoHorizon) { [System.IO.File]::WriteAllText($bundledMark, "$($hm.version) $mfSha") }

$bundle = Join-Path $env:LOCALAPPDATA "LunaClientBuild\target\release\bundle\nsis"
$setup = "LunaClient_${version}_x64-setup.exe"
Copy-Item (Join-Path $bundle $setup) $out -Force
Copy-Item (Join-Path $bundle "$setup.sig") $out -Force

# latest.json cho máy chủ cập nhật https://luna.asgmc.net/update/ (đưa lên bằng scripts\publish-release.ps1).
$latest = [ordered]@{
  version   = $version
  notes     = $notes
  pub_date  = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
  platforms = [ordered]@{
    "windows-x86_64" = [ordered]@{
      signature = (Get-Content (Join-Path $out "$setup.sig") -Raw).Trim()
      url       = "https://luna.asgmc.net/download/$setup"
    }
  }
}
# Ghi UTF-8 KHÔNG BOM: Set-Content -Encoding utf8 của PowerShell 5.1 thêm BOM, updater Tauri đọc JSON sẽ lỗi.
[System.IO.File]::WriteAllText((Join-Path $out "latest.json"), ($latest | ConvertTo-Json -Depth 5), (New-Object System.Text.UTF8Encoding $false))
Write-Host "Xong: $out\$setup" -ForegroundColor Green
