<#
  Cập nhật dịch vụ huy hiệu (services/badge-api) trên VPS.

  Cách dùng (PowerShell, tại thư mục project):
      .\scripts\deploy-badge-api.ps1           # gửi mã, build trên VPS, khởi động lại unit luna-badge

  Unit: deploy/luna-badge.service. Chế độ Arcana đã gỡ 28/11/2026: lần deploy đầu sau đó xoá luôn gói cũ
  /opt/luna-badge/arcana/ trên VPS.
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
$sshArgs = @("-i", $Key, "-o", "IdentitiesOnly=yes", "-o", "BatchMode=yes", "-o", "ConnectTimeout=20")

# Mã nguồn (không gửi target/).
$tmp = Join-Path $env:TEMP "luna-badge-api.tar"
if (Test-Path $tmp) { Remove-Item $tmp -Force }
# tar của Windows: chạy từ Git Bash thì `tar` trúng GNU tar, coi "C:\..." là máy từ xa.
& "$env:SystemRoot\System32\tar.exe" -cf $tmp -C services/badge-api --exclude=target Cargo.toml Cargo.lock src deploy
if ($LASTEXITCODE -ne 0) { throw "Đóng gói mã lỗi" }
scp @sshArgs $tmp "${User}@${HostName}:/tmp/luna-badge-api.tar"
if ($LASTEXITCODE -ne 0) { throw "scp mã lỗi" }
Remove-Item $tmp -Force

$remote = @'
set -euo pipefail
mkdir -p ~/luna-badge-api
tar -xf /tmp/luna-badge-api.tar -C ~/luna-badge-api
rm -f /tmp/luna-badge-api.tar
# Chế độ Arcana đã gỡ (28/11/2026): xoá gói ảnh riêng còn trên VPS.
sudo rm -rf /opt/luna-badge/arcana
bash ~/luna-badge-api/deploy/setup-server.sh
curl -fsS http://127.0.0.1:8095/health && echo
'@
$script = Join-Path $env:TEMP "luna-badge-deploy.sh"
[System.IO.File]::WriteAllText($script, ($remote -replace "`r`n", "`n"), (New-Object System.Text.UTF8Encoding $false))
scp @sshArgs $script "${User}@${HostName}:/tmp/luna-badge-deploy.sh"
if ($LASTEXITCODE -ne 0) { throw "scp script lỗi" }
Remove-Item $script -Force
ssh @sshArgs "$User@$HostName" "bash /tmp/luna-badge-deploy.sh; rc=`$?; rm -f /tmp/luna-badge-deploy.sh; exit `$rc"
if ($LASTEXITCODE -ne 0) { throw "Cập nhật trên VPS lỗi" }
Write-Host "Xong: https://luna-badge.asgmc.net/health" -ForegroundColor Green
