<#
  Phát hành bản launcher đã build lên https://luna.asgmc.net (web tải + máy chủ cập nhật).

  Cách dùng (PowerShell, tại thư mục project), sau .\scripts\build-installer.ps1:
      .\scripts\publish-release.ps1

  Đưa lên VPS:
    /var/www/luna/files/download/LunaClient_<ver>_x64-setup.exe   (giữ 3 bản gần nhất)
    /var/www/luna/files/download/LunaClient-Setup.exe             (symlink → bản mới nhất, nút "Tải" trên web)
    + gói Linux nếu có trong release\linux (build-linux.ps1): .AppImage / .deb / .rpm, symlink
      LunaClient-x86_64.AppImage, LunaClient-amd64.deb, LunaClient-x86_64.rpm
    /var/www/luna/files/update/news.json                          (tin tức + ghi chú phát hành, scripts\publish-news.ps1)
    /var/www/luna/files/update/latest.json                        (updater Tauri đọc file này — ĐƯA LÊN SAU CÙNG)
  Hạ tầng (nginx + tunnel) dựng bằng D:\web\luna-site\deploy\setup-server.sh.
#>
param(
  [string]$HostName = $(if ($env:LUNA_VPS_HOST) { $env:LUNA_VPS_HOST } else { throw "Đặt biến môi trường LUNA_VPS_HOST (IP/host VPS) trước khi chạy." }),
  [string]$User = "ubuntu",
  [string]$Key = "$env:USERPROFILE\.ssh\luna_vps"
)

$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root

if (-not (Test-Path $Key)) { throw "Không thấy SSH key: $Key (truyền đường dẫn khác bằng -Key)" }
$version = (Get-Content "src-tauri\tauri.conf.json" -Raw | ConvertFrom-Json).version
$setup = "LunaClient_${version}_x64-setup.exe"
$exe = Join-Path $root "release\$setup"
$latest = Join-Path $root "release\latest.json"
if (-not (Test-Path $exe)) { throw "Chưa có $exe — chạy .\scripts\build-installer.ps1 trước." }
$meta = Get-Content $latest -Raw -Encoding UTF8 | ConvertFrom-Json
if ($meta.version -ne $version) { throw "latest.json là bản $($meta.version), không khớp $version — build lại." }
if ($meta.platforms.'windows-x86_64'.url -notlike "https://luna.asgmc.net/download/*") { throw "URL trong latest.json không trỏ luna.asgmc.net — build lại." }

$sshArgs = @("-i", $Key, "-o", "IdentitiesOnly=yes", "-o", "BatchMode=yes", "-o", "ConnectTimeout=20")
$F = "/var/www/luna/files"
Write-Host ">>> Tải $setup lên $User@$HostName" -ForegroundColor Cyan
scp @sshArgs $exe "${User}@${HostName}:$F/download/.$setup.part"
if ($LASTEXITCODE -ne 0) { throw "scp bộ cài lỗi" }
# Gói Linux cùng phiên bản (không bắt buộc): đã ký bởi build-linux.ps1, có mục trong latest.json.
$linux = @(Get-ChildItem (Join-Path $root "release\linux") -File -ErrorAction SilentlyContinue |
  Where-Object { $_.Name -match "[_-]$([regex]::Escape($version))[_-]" -and $_.Extension -in ".AppImage", ".deb", ".rpm" })
# Lưu ý: PowerShell không phân biệt hoa thường — đừng đặt biến vòng lặp là $f (trùng $F ở trên).
foreach ($pkg in $linux) {
  if (-not ($meta.platforms.PSObject.Properties.Value.url -contains "https://luna.asgmc.net/download/$($pkg.Name)")) {
    throw "$($pkg.Name) chưa có trong latest.json — chạy lại build-linux.ps1."
  }
  Write-Host ">>> Tải $($pkg.Name)" -ForegroundColor Cyan
  scp @sshArgs $pkg.FullName "${User}@${HostName}:$F/download/.$($pkg.Name).part"
  if ($LASTEXITCODE -ne 0) { throw "scp $($pkg.Name) lỗi" }
}
# Horizon bản Luna đã nhét vào bộ cài (build-installer.ps1): máy chủ phải có ĐÚNG manifest đó, nếu không launcher mới
# thấy SHA-256 khác và tải lại exe. Máy chủ chưa có thì đưa lên (trước latest.json).
$bundledMark = Join-Path $root "release\horizon-bundled.txt"
if (Test-Path $bundledMark) {
  $hzDir = "$env:LOCALAPPDATA\LunaClientBuild\horizon-luna"
  $wantSha = ((Get-Content $bundledMark -Raw).Trim() -split ' ')[-1]
  $hzMf = Join-Path $hzDir "luna-horizon.json"
  if (-not (Test-Path $hzMf) -or (Get-FileHash $hzMf -Algorithm SHA256).Hash.ToLower() -ne $wantSha) {
    throw "Horizon đã dựng ở $hzDir không còn là bản trong bộ cài (đã dựng lại sau khi build?) — chạy lại build-installer.ps1."
  }
  $liveSha = $null
  try {
    $live = Invoke-WebRequest -UseBasicParsing "https://luna.asgmc.net/update/horizon/luna-horizon.json" -Headers @{ "Cache-Control" = "no-cache" }
    $liveSha = [BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash($live.RawContentStream.ToArray())).Replace("-", "").ToLower()
  } catch { Write-Host "Chưa có manifest Horizon trên máy chủ." }
  if ($liveSha -ne $wantSha) {
    & (Join-Path $PSScriptRoot "publish-horizon-luna.ps1") -UploadOnly -HostName $HostName -User $User -Key $Key
  } else {
    Write-Host ">>> Máy chủ đã có đúng Horizon bản Luna trong bộ cài" -ForegroundColor Cyan
  }
}
$linuxCmds = ($linux | ForEach-Object {
  $stable = switch ($_.Extension) { ".AppImage" { "LunaClient-x86_64.AppImage" } ".deb" { "LunaClient-amd64.deb" } ".rpm" { "LunaClient-x86_64.rpm" } }
  $glob = switch ($_.Extension) { ".AppImage" { "LunaClient_*_amd64.AppImage" } ".deb" { "LunaClient_*_amd64.deb" } ".rpm" { "LunaClient-*.x86_64.rpm" } }
  "mv -f `".$($_.Name).part`" `"$($_.Name)`"; chmod 644 `"$($_.Name)`"; ln -sfn `"$($_.Name)`" $stable.next; mv -Tf $stable.next $stable; ls -1t $glob | tail -n +4 | xargs -r rm -f"
}) -join "`n"
scp @sshArgs $latest "${User}@${HostName}:$F/update/.latest.json.part"
if ($LASTEXITCODE -ne 0) { throw "scp latest.json lỗi" }

# Tin tức + ghi chú phát hành lên trước latest.json: launcher thấy bản mới là đã có ghi chú để hiện.
& (Join-Path $PSScriptRoot "publish-news.ps1") -HostName $HostName -User $User -Key $Key

# Đổi tên nguyên tử: người đang tải không bao giờ nhận file dở; latest.json đổi cuối cùng
# để updater chỉ thấy bản mới khi file .exe đã sẵn sàng.
$remote = @"
set -e
cd $F/download
mv -f ".$setup.part" "$setup"
chmod 644 "$setup"
ln -sfn "$setup" LunaClient-Setup.exe.next
mv -Tf LunaClient-Setup.exe.next LunaClient-Setup.exe
ls -1t LunaClient_*_x64-setup.exe | tail -n +4 | xargs -r rm -f
$linuxCmds
cd $F/update
chmod 644 .latest.json.part
mv -f .latest.json.part latest.json
echo "published $version"
"@
ssh @sshArgs "$User@$HostName" ($remote -replace "`r", "")
if ($LASTEXITCODE -ne 0) { throw "Lệnh trên VPS lỗi" }

$check = Invoke-WebRequest -UseBasicParsing "https://luna.asgmc.net/update/latest.json" -Headers @{ "Cache-Control" = "no-cache" }
Write-Host ">>> Xong: https://luna.asgmc.net/download/$setup (latest.json: $(($check.Content | ConvertFrom-Json).version))" -ForegroundColor Green
