<#
  Đưa gói cosmetics lên VPS và thêm vào danh mục (services/badge-api/src/cosmetics.rs).

  Cách dùng (PowerShell, tại thư mục project):
      python scripts\make-cosmetic-pack.py cape <id> "<Tên>" <ảnh hoặc thư-mục-frames> [--fps 20]
      .\scripts\upload-cosmetics.ps1 -Pack moon,aurora -Access free
      .\scripts\upload-cosmetics.ps1 -Pack luna_eclipse,neon_horizon -Access plus -Sort 10

  Gói lấy ở %LOCALAPPDATA%\LunaClientBuild\cosmetics\<id>.zip. Thêm lại cùng id = cập nhật (version tăng, mọi người tải bản mới).
  Quản trị khác (tặng, LunaClient+, ẩn): ssh vào VPS rồi
      sudo -u lunabadge env LUNA_DB=/var/lib/luna-badge/luna.db LUNA_COSMETICS=/var/lib/luna-badge/cosmetics /opt/luna-badge/luna-badge-api admin
#>
param(
  [Parameter(Mandatory = $true)][string[]]$Pack,
  [ValidateSet("free", "plus", "grant")][string]$Access = "free",
  [int]$Sort = 0,
  [string]$HostName = $(if ($env:LUNA_VPS_HOST) { $env:LUNA_VPS_HOST } else { throw "Đặt biến môi trường LUNA_VPS_HOST (IP/host VPS) trước khi chạy." }),
  [string]$User = "ubuntu",
  [string]$Key = "$env:USERPROFILE\.ssh\luna_vps"
)

$ErrorActionPreference = "Stop"
if (-not (Test-Path $Key)) { throw "Không thấy SSH key: $Key (truyền đường dẫn khác bằng -Key)" }
$sshArgs = @("-i", $Key, "-o", "IdentitiesOnly=yes", "-o", "BatchMode=yes", "-o", "ConnectTimeout=20")
$dir = Join-Path $env:LOCALAPPDATA "LunaClientBuild\cosmetics"

$admin = "sudo -u lunabadge env LUNA_DB=/var/lib/luna-badge/luna.db LUNA_COSMETICS=/var/lib/luna-badge/cosmetics /opt/luna-badge/luna-badge-api admin"
$i = 0
# Gọi bằng `powershell -File` thì "a,b" đến dưới dạng MỘT chuỗi → tự tách theo dấu phẩy.
$Pack = @($Pack | ForEach-Object { $_ -split "," } | ForEach-Object { $_.Trim() } | Where-Object { $_ })
foreach ($p in $Pack) {
  if ($p -notmatch '^[a-z0-9_]{1,40}$') { throw "id gói không hợp lệ: $p" }
  $zip = Join-Path $dir "$p.zip"
  if (-not (Test-Path $zip)) { throw "Thiếu $zip — chạy scripts\make-cosmetic-pack.py trước" }
  scp @sshArgs $zip "${User}@${HostName}:/tmp/luna-cosmetic-$p.zip"
  if ($LASTEXITCODE -ne 0) { throw "scp $p lỗi" }
  $sortThis = $Sort + $i
  ssh @sshArgs "$User@$HostName" "sudo chmod 644 /tmp/luna-cosmetic-$p.zip && $admin add /tmp/luna-cosmetic-$p.zip $Access $sortThis; rc=`$?; rm -f /tmp/luna-cosmetic-$p.zip; exit `$rc"
  if ($LASTEXITCODE -ne 0) { throw "Thêm $p lỗi" }
  $i++
}
ssh @sshArgs "$User@$HostName" "$admin list"
Write-Host "Xong: https://luna-badge.asgmc.net/v1/cosmetics/catalog" -ForegroundColor Green
