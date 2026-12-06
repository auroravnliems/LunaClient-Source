<#
  Build gói Linux (.deb, .rpm, .AppImage) của LunaClient trên VPS trong Docker, rồi ký cập nhật NGAY TRÊN MÁY NÀY.

  Thứ tự phát hành một bản:
      .\scripts\build-installer.ps1    # Windows (.exe) + tạo release\latest.json
      .\scripts\build-linux.ps1        # Linux → release\linux\ + thêm mục linux vào latest.json
      .\scripts\publish-release.ps1    # đưa tất cả lên https://luna.asgmc.net

  - Container: scripts\linux\Dockerfile (Ubuntu 22.04). Giới hạn 2 CPU / 2,5 GB RAM, nice 10 để không làm lag
    các server game trên VPS. Lần đầu ~20 phút (tải image + build lạnh), các lần sau nhanh hơn nhờ volume cache.
  - Khoá ký cập nhật (.keys\updater.key) KHÔNG bao giờ được gửi lên VPS: VPS chỉ build, việc ký làm ở đây.
#>
param(
  [string]$HostName = $(if ($env:LUNA_VPS_HOST) { $env:LUNA_VPS_HOST } else { throw "Đặt biến môi trường LUNA_VPS_HOST (IP/host VPS) trước khi chạy." }),
  [string]$User = "ubuntu",
  [string]$Key = "$env:USERPROFILE\.ssh\luna_vps"
)

$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root

if (-not (Test-Path $Key)) { throw "Không thấy SSH key: $Key" }
$keyFile = Join-Path $root ".keys\updater.key"
if (-not (Test-Path $keyFile)) { throw "Thiếu khoá ký cập nhật .keys\updater.key" }
$version = (Get-Content "src-tauri\tauri.conf.json" -Raw | ConvertFrom-Json).version
$latestPath = Join-Path $root "release\latest.json"
if (-not (Test-Path $latestPath)) { throw "Chưa có release\latest.json — chạy .\scripts\build-installer.ps1 trước." }
# -Encoding UTF8: PowerShell 5.1 mặc định đọc ANSI → ghi chú tiếng Việt bị hỏng khi ghi lại.
$latest = Get-Content $latestPath -Raw -Encoding UTF8 | ConvertFrom-Json
if ($latest.version -ne $version) { throw "latest.json là bản $($latest.version), không khớp $version — chạy build-installer.ps1 trước." }

$stamp = Get-Date -Format "yyyyMMdd-HHmmss"
$archive = Join-Path $env:TEMP "luna-linux-src-$stamp.tar.gz"
Write-Host ">>> Đóng gói mã nguồn $version" -ForegroundColor Cyan
# tar.exe của Windows (bsdtar): chạy từ Git Bash thì "tar" là GNU tar, hiểu "C:" là máy từ xa.
# "^./mod": neo ở gốc — "./mod" trần khớp cả crates/luna-core/assets/mod (jar mod nhúng) và làm build Linux thiếu file.
& "$env:WINDIR\System32\tar.exe" -czf $archive --exclude=./node_modules --exclude=./out --exclude=./.next --exclude=./target --exclude=./release `
  --exclude=./.keys --exclude=./.git --exclude=./.idea --exclude=./services --exclude=^./mod `
  --exclude=./src-tauri/target --exclude=./src-tauri/gen --exclude=*.tsbuildinfo -C $root .
if ($LASTEXITCODE -ne 0) { throw "Nén mã nguồn lỗi" }

$sshArgs = @("-i", $Key, "-o", "IdentitiesOnly=yes", "-o", "BatchMode=yes", "-o", "ConnectTimeout=20", "-o", "ServerAliveInterval=30")
try {
  Write-Host ">>> Tải mã nguồn lên $User@$HostName" -ForegroundColor Cyan
  ssh @sshArgs "$User@$HostName" "mkdir -p ~/luna-linux-build"
  scp @sshArgs $archive "${User}@${HostName}:luna-linux-build/src.tar.gz"
  if ($LASTEXITCODE -ne 0) { throw "scp mã nguồn lỗi" }

  $remote = @'
set -euo pipefail
B=$HOME/luna-linux-build
sudo rm -rf "$B/src" "$B/out"
mkdir -p "$B/src" "$B/out"
tar -xzf "$B/src.tar.gz" -C "$B/src"
sudo docker build -q -t luna-linux-build "$B/src/scripts/linux"
sudo docker run --rm --cpus 2 --memory 2500m --memory-swap 3500m -e CARGO_BUILD_JOBS=2 \
  -v "$B/src:/src" -v "$B/out:/out" \
  -v luna-linux-target:/target -v luna-linux-cargo:/opt/cargo/registry -v luna-linux-npm:/root/.npm \
  luna-linux-build nice -n 10 bash /src/scripts/linux/build-in-container.sh
sudo chown -R "$(id -u):$(id -g)" "$B/out"
'@
  Write-Host ">>> Build trong Docker trên VPS (lâu, cứ để chạy)..." -ForegroundColor Cyan
  ssh @sshArgs "$User@$HostName" ($remote -replace "`r", "")
  if ($LASTEXITCODE -ne 0) { throw "Build Linux trên VPS lỗi" }

  $dest = Join-Path $root "release\linux"
  New-Item -ItemType Directory -Force $dest | Out-Null
  Get-ChildItem $dest -File | Remove-Item
  scp @sshArgs "${User}@${HostName}:luna-linux-build/out/*" $dest
  if ($LASTEXITCODE -ne 0) { throw "Tải gói Linux về lỗi" }
}
finally {
  Remove-Item $archive -ErrorAction SilentlyContinue
}

# Ký từng gói tại máy này (updater Tauri v2 ký thẳng file .AppImage/.deb/.rpm).
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = ""
# build-installer.ps1 chạy cùng phiên PowerShell đặt sẵn khoá vào biến này → tauri báo xung đột với -f (lỗi 0.1.7).
Remove-Item Env:TAURI_SIGNING_PRIVATE_KEY -ErrorAction SilentlyContinue
$files = @{
  appimage = Get-ChildItem $dest -Filter "*_${version}_*.AppImage" | Select-Object -First 1
  deb      = Get-ChildItem $dest -Filter "*_${version}_*.deb" | Select-Object -First 1
  rpm      = Get-ChildItem $dest -Filter "*-${version}-*.rpm" | Select-Object -First 1
}
foreach ($k in $files.Keys) { if (-not $files[$k]) { throw "Không thấy gói $k bản $version trong $dest" } }
foreach ($f in $files.Values) {
  # Gọi qua cmd: PowerShell 5.1 bỏ mất đối số rỗng ("" của -p) khi gọi chương trình ngoài.
  Remove-Item "$($f.FullName).sig" -ErrorAction SilentlyContinue
  $p = Start-Process cmd.exe -ArgumentList "/c npx tauri signer sign -f `"$keyFile`" -p `"`" --app-version $version `"$($f.FullName)`" < NUL > NUL" -NoNewWindow -Wait -PassThru
  if ($p.ExitCode -ne 0 -or -not (Test-Path "$($f.FullName).sig")) { throw "Ký $($f.Name) lỗi" }
}

function Entry($f) {
  [ordered]@{
    signature = (Get-Content "$($f.FullName).sig" -Raw).Trim()
    url       = "https://luna.asgmc.net/download/$($f.Name)"
  }
}
# Updater chọn khoá "<os>-<arch>-<kiểu cài>" trước, không có thì "<os>-<arch>" (bản AppImage chạy mọi distro).
$platforms = [ordered]@{}
foreach ($p in $latest.platforms.PSObject.Properties) { if ($p.Name -notlike "linux-*") { $platforms[$p.Name] = $p.Value } }
$platforms["linux-x86_64"] = Entry $files.appimage
$platforms["linux-x86_64-appimage"] = Entry $files.appimage
$platforms["linux-x86_64-deb"] = Entry $files.deb
$platforms["linux-x86_64-rpm"] = Entry $files.rpm
$out = [ordered]@{ version = $latest.version; notes = $latest.notes; pub_date = $latest.pub_date; platforms = $platforms }
[System.IO.File]::WriteAllText($latestPath, ($out | ConvertTo-Json -Depth 6), (New-Object System.Text.UTF8Encoding $false))

Write-Host ">>> Xong: $dest" -ForegroundColor Green
$files.Values | ForEach-Object { "    {0}  ({1:N1} MB)" -f $_.Name, ($_.Length / 1MB) }
