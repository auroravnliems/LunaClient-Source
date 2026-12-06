<#
  Tự động phát hành gói Horizon bản Luna TRỌN BỘ (Linux, macOS arm64/x64) sau khi CI GitHub build xong:
    1. chờ lần chạy workflow `horizon.yml` (mới nhất trên main, hoặc -RunId) kết thúc — lỗi thì dừng, không đưa gì lên;
    2. gọi publish-horizon-luna.ps1 -FullRun <id> -ReuseClient -Mirror -Upload: tải artifact, ký manifest bằng khoá trên máy
       này (khoá không bao giờ lên GitHub), đưa lên VPS; gói Windows giữ nguyên tệp đang phát hành (máy Windows không tải lại);
    3. tải lại manifest trên web, kiểm đủ mục `full` cho 3 nền tảng và SHA-256 từng gói khớp tệp đã đưa lên.

  Chạy (PowerShell, tại thư mục project):
      .\scripts\auto-publish-horizon.ps1                 (lần chạy mới nhất)
      .\scripts\auto-publish-horizon.ps1 -RunId 46140015283
  -DryRun: dựng + ký nhưng KHÔNG đưa lên VPS.
#>
param(
  [string]$RunId,
  [string]$Version = "nightly-2026-11-18-0b14f8a",
  [string]$Repo = "auroravnliems/LunaClient",
  [string]$GhExe = "C:\Program Files\GitHub CLI\gh.exe",
  [string]$ManifestUrl = "https://luna.asgmc.net/update/horizon/luna-horizon.json",
  [switch]$DryRun
)

$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root

if (-not $RunId) {
  $RunId = (& $GhExe run list --repo $Repo --workflow horizon.yml --branch main --limit 1 --json databaseId -q ".[0].databaseId").Trim()
  if (-not $RunId) { throw "Không thấy lần chạy nào của horizon.yml" }
}
Write-Host ">>> Chờ CI Horizon (lần chạy $RunId) ..." -ForegroundColor Cyan
& $GhExe run watch $RunId --repo $Repo --exit-status --interval 60 | Out-Null
$conclusion = (& $GhExe run view $RunId --repo $Repo --json conclusion -q ".conclusion").Trim()
if ($conclusion -ne "success") {
  & $GhExe run view $RunId --repo $Repo
  throw "CI Horizon lần $RunId kết thúc '$conclusion' — không phát hành"
}
Write-Host ">>> CI xanh, dựng + ký manifest" -ForegroundColor Green

$pub = @{ Version = $Version; Mirror = $true; FullRun = $RunId; ReuseClient = $true; Upload = (-not $DryRun) }
& (Join-Path $PSScriptRoot "publish-horizon-luna.ps1") @pub
if ($DryRun) { Write-Host ">>> -DryRun: đã dựng, chưa đưa lên"; return }

# Kiểm bản trên web.
$live = Invoke-RestMethod -UseBasicParsing "$ManifestUrl`?t=$([DateTimeOffset]::UtcNow.ToUnixTimeSeconds())"
$built = Get-Content (Join-Path "$env:LOCALAPPDATA\LunaClientBuild\horizon-luna" "luna-horizon.json") -Raw -Encoding UTF8 | ConvertFrom-Json
$bad = @()
foreach ($asset in "horizon-linux-x86_64.tar.gz", "horizon-macos-arm64.zip", "horizon-macos-x64.zip") {
  $l = $live.full.$asset; $b = $built.full.$asset
  if (-not $l) { $bad += "web thiếu $asset"; continue }
  if ($l.sha256 -ne $b.sha256) { $bad += "$asset SHA-256 trên web khác bản dựng" }
  $head = Invoke-WebRequest -UseBasicParsing -Method Head $l.url
  if ([int64]$head.Headers["Content-Length"] -ne [int64]$l.size) { $bad += "$asset trên web sai kích thước" }
}
if ($live.clients.'horizon-windows-x64.zip'.sha256 -ne $built.clients.'horizon-windows-x64.zip'.sha256) { $bad += "gói Windows trên web khác bản dựng" }
if ($bad) { throw "Kiểm sau phát hành lỗi:`n$($bad -join "`n")" }
Write-Host ">>> Đã phát hành + kiểm xong: Linux/macOS tải được Horizon bản Luna ($Version, CI $RunId)" -ForegroundColor Green
