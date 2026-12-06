<#
  Đưa tin tức + ghi chú phát hành lên https://luna.asgmc.net/update/news.json (launcher đọc khi mở tab Tin tức).

  Cách dùng (PowerShell, tại thư mục project):
      .\scripts\publish-news.ps1
  Nguồn:
    release-notes.json        ghi chú từng bản (mới nhất trước) — publish-release.ps1 tự gọi script này
    branding/brands.json      mục "news" = tin thường (sửa rồi chạy lại script này, KHÔNG cần build lại launcher)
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

# PowerShell 5.1: ConvertFrom-Json trả cả mảng thành MỘT phần tử pipeline → gán biến trước rồi mới bọc @().
$releases = Get-Content "release-notes.json" -Raw -Encoding UTF8 | ConvertFrom-Json
$releases = @($releases)
$brands = Get-Content "branding\brands.json" -Raw -Encoding UTF8 | ConvertFrom-Json
foreach ($r in $releases) {
  if (-not $r.version -or $r.date -notmatch '^\d{4}-\d{2}-\d{2}$' -or -not $r.title -or -not $r.items) {
    throw "release-notes.json: mục '$($r.version)' thiếu version / date (YYYY-MM-DD) / title / items"
  }
}
# Bản im lặng ("silent": true) không lên Tin tức / "Có gì mới".
$public = @($releases | Where-Object { -not $_.silent })
$news = [ordered]@{
  releases      = @($public[0..([Math]::Min(20, $public.Count) - 1)])
  announcements = @($brands.news)
}
$out = Join-Path $root "release\news.json"
New-Item -ItemType Directory -Force (Split-Path $out) | Out-Null
# UTF-8 không BOM (serde của launcher không đọc được BOM).
[System.IO.File]::WriteAllText($out, ($news | ConvertTo-Json -Depth 6), (New-Object System.Text.UTF8Encoding $false))

$sshArgs = @("-i", $Key, "-o", "IdentitiesOnly=yes", "-o", "BatchMode=yes", "-o", "ConnectTimeout=20")
$F = "/var/www/luna/files/update"
scp @sshArgs $out "${User}@${HostName}:$F/.news.json.part"
if ($LASTEXITCODE -ne 0) { throw "scp news.json lỗi" }
ssh @sshArgs "$User@$HostName" "chmod 644 $F/.news.json.part && mv -f $F/.news.json.part $F/news.json"
if ($LASTEXITCODE -ne 0) { throw "Đổi tên news.json trên VPS lỗi" }

$check = Invoke-WebRequest -UseBasicParsing "https://luna.asgmc.net/update/news.json" -Headers @{ "Cache-Control" = "no-cache" }
$got = [System.Text.Encoding]::UTF8.GetString($check.RawContentStream.ToArray()) | ConvertFrom-Json
Write-Host ">>> news.json: $(@($got.releases).Count) bản cập nhật, $(@($got.announcements).Count) tin (mới nhất: $($got.releases[0].version))" -ForegroundColor Green
