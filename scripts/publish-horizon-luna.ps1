<#
  Phát hành Horizon bản Luna (exe giao diện LunaClient build từ fork D:\Others\LunaHorizon, nhánh `luna`).

  Launcher (crates/luna-core/src/horizon/luna.rs) đọc manifest ký Ed25519:
      https://luna.asgmc.net/update/horizon/luna-horizon.json (+ .sig)
  → ghim đúng Nightly đó, tải exe Luna (file nén) và chạy thay horizon-client chính thức.

  Cách dùng (PowerShell, tại thư mục project), sau khi build fork ĐÚNG commit của Nightly:
      .\scripts\publish-horizon-luna.ps1 -Version nightly-2026-11-18-0b14f8a -Mirror            (chỉ dựng thư mục, không đưa lên)
      .\scripts\publish-horizon-luna.ps1 -Version nightly-2026-11-18-0b14f8a -Mirror -Upload    (đưa lên VPS)

  -Mirror: chép kèm file Nightly CHÍNH THỨC (zip + SHA256SUMS + SHA256SUMS.v2.sig) vào <Version>/ để launcher vẫn cài được
           bản đã ghim khi GitHub đã sang Nightly mới (release `nightly` chỉ giữ bản mới nhất). Chỉ tải được khi GitHub
           còn đúng bản này. Launcher kiểm chữ ký Horizon cho các file này như khi tải từ GitHub.
  Khoá ký: -KeyFile (mặc định %LOCALAPPDATA%\LunaClientBuild\keys\horizon-luna.key, KHÔNG đưa vào repo).
  -UploadOnly: KHÔNG dựng lại, đưa nguyên thư mục đã dựng (-OutDir) lên VPS — publish-release.ps1 dùng để đưa đúng bản Horizon
           đã nhét vào bộ cài (build-installer.ps1). Bản và gương lấy từ manifest đã dựng, không cần -Version.
  -FullRun <id>: tải gói Horizon Luna TRỌN BỘ (Linux, macOS arm64/x64) mà workflow `horizon.yml` của repo GitHub dựng ở lần
           chạy <id> (gh run list --workflow horizon.yml), thêm vào mục `full` của manifest → launcher macOS/Linux cài thẳng gói
           này (bản chính thức của các nền tảng đó không còn chỗ tải). Cần gh đã đăng nhập.
  -ReuseClient: GIỮ NGUYÊN gói exe Windows của manifest đã dựng ở -OutDir (cùng tệp, cùng SHA-256 → máy Windows không tải
           lại), chỉ thay mục `full`. Dùng khi chỉ phát hành gói trọn bộ Linux/macOS mới (auto-publish-horizon.ps1).
  Chạy thử cục bộ: -BaseUrl http://127.0.0.1:8765/ rồi phục vụ -OutDir bằng `python -m http.server 8765 --bind 127.0.0.1`
           và đặt LUNA_HORIZON_MANIFEST=http://127.0.0.1:8765/luna-horizon.json cho launcher / horizon_smoke.
#>
param(
  [string]$Version,
  [string]$Exe = "D:\Others\LunaHorizon-target\release\horizon-official.exe",
  [string]$Fork = "D:\Others\LunaHorizon",
  [string]$KeyFile = "$env:LOCALAPPDATA\LunaClientBuild\keys\horizon-luna.key",
  [string]$BaseUrl = "https://luna.asgmc.net/update/horizon/",
  [string]$OutDir = "$env:LOCALAPPDATA\LunaClientBuild\horizon-luna",
  [switch]$Mirror,
  [switch]$Upload,
  [switch]$UploadOnly,
  [switch]$ReuseClient,
  [string]$FullRun,
  [string]$Repo = "auroravnliems/LunaClient",
  [string]$GhExe = "C:\Program Files\GitHub CLI\gh.exe",
  [string]$HostName = $(if ($env:LUNA_VPS_HOST) { $env:LUNA_VPS_HOST } else { throw "Đặt biến môi trường LUNA_VPS_HOST (IP/host VPS) trước khi chạy." }),
  [string]$User = "ubuntu",
  [string]$Key = "$env:USERPROFILE\.ssh\luna_vps"
)

$ErrorActionPreference = "Stop"
# Máy phát hành mặc định Rust bản GNU (rust-toolchain.toml chỉ ghi "stable") → thiếu dlltool; ép bản MSVC.
if (-not $env:RUSTUP_TOOLCHAIN) { $env:RUSTUP_TOOLCHAIN = "stable-x86_64-pc-windows-msvc" }
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem

$mf = Join-Path $OutDir "luna-horizon.json"
if ($UploadOnly) {
  $Upload = $true
  if (-not (Test-Path $mf) -or -not (Test-Path "$mf.sig")) { throw "Chưa dựng Horizon ở $OutDir" }
  $hm = Get-Content $mf -Raw -Encoding UTF8 | ConvertFrom-Json
  $Version = $hm.version
  $clientName = ($hm.clients.'horizon-windows-x64.zip'.url -split '/')[-1]
  $clientZip = Join-Path $OutDir $clientName
  if ((Get-FileHash $clientZip -Algorithm SHA256).Hash.ToLower() -ne $hm.clients.'horizon-windows-x64.zip'.sha256.ToLower()) {
    throw "$clientName không khớp SHA-256 trong manifest đã dựng"
  }
  $Mirror = [bool]$hm.officialMirror
  Write-Host ">>> Đưa Horizon bản Luna đã dựng lên: $Version (fork $($hm.forkCommit.Substring(0, 10)))" -ForegroundColor Cyan
} else {
if (-not $Version) { throw "Thiếu -Version (dạng nightly-<ngày>-<commit>)" }
if ($Version -notmatch '^nightly-(\d{4}-\d{2}-\d{2})-([0-9a-f]{7,40})$') { throw "Version phải dạng nightly-<ngày>-<commit>: $Version" }
$date = $Matches[1]; $commit = $Matches[2]
$title = "Nightly $date $([char]0x00B7) $commit"
if (-not $BaseUrl.EndsWith("/")) { $BaseUrl += "/" }
if (-not $ReuseClient -and -not (Test-Path $Exe)) { throw "Không thấy exe fork: $Exe (build fork trước)" }
if (-not (Test-Path $KeyFile)) { throw "Không thấy khoá ký: $KeyFile" }

# Fork phải dựng trên đúng commit của Nightly và không có thay đổi chưa commit (mã phát hành phải khớp mã công khai).
$forkHead = (git -C $Fork rev-parse HEAD).Trim()
git -C $Fork merge-base --is-ancestor $commit HEAD
if ($LASTEXITCODE -ne 0) {
  # Fork công khai nhập mã Nightly thành MỘT commit gộp (f45413d0cb, không mang lịch sử gốc) → chấp nhận khi có commit tổ tiên
  # của HEAD mang đúng cây mã của commit Nightly.
  $want = (git -C $Fork rev-parse "$commit^{tree}").Trim()
  $same = git -C $Fork log --format="%H %T" HEAD | Where-Object { ($_ -split ' ')[1] -eq $want } | Select-Object -First 1
  if (-not $same) { throw "Fork HEAD $forkHead không dựng trên commit $commit của Nightly" }
  Write-Host "Fork dựng trên $($same.Substring(0, 10)) (cùng cây mã với Nightly $commit)"
}
$dirty = git -C $Fork status --porcelain --untracked-files=no
if ($dirty) { Write-Warning "Fork còn thay đổi chưa commit — commit trước khi phát hành thật:`n$dirty" }
New-Item -ItemType Directory -Force $OutDir | Out-Null
$clientCommit = $forkHead
$clientBuilt = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds()
if ($ReuseClient) {
  if (-not (Test-Path $mf)) { throw "-ReuseClient: chưa có manifest đã dựng ở $OutDir" }
  $old = Get-Content $mf -Raw -Encoding UTF8 | ConvertFrom-Json
  if ($old.version -ne $Version) { throw "-ReuseClient: manifest đã dựng là $($old.version), không phải $Version" }
  $oc = $old.clients.'horizon-windows-x64.zip'
  $clientName = ($oc.url -split '/')[-1]
  $clientZip = Join-Path $OutDir $clientName
  $clientSha = (Get-FileHash $clientZip -Algorithm SHA256).Hash.ToLower()
  if ($clientSha -ne $oc.sha256.ToLower()) { throw "-ReuseClient: $clientName không khớp SHA-256 trong manifest đã dựng" }
  $clientSize = (Get-Item $clientZip).Length
  $clientCommit = $old.forkCommit
  $clientBuilt = if ($old.clientBuilt) { [int64]$old.clientBuilt } else { 0 }
  Write-Host "Giữ nguyên gói Windows $clientName (fork $($clientCommit.Substring(0, 10)))"
} else {
if ((Get-Item $Exe).LastWriteTime -lt [datetime](git -C $Fork log -1 --format=%cI)) { Write-Warning "Exe cũ hơn commit mới nhất của fork — build lại?" }
$clientName = "luna-horizon-client-$Version-windows-x64.zip"
$clientZip = Join-Path $OutDir $clientName
Remove-Item $clientZip -ErrorAction SilentlyContinue
Write-Host "Nén exe → $clientName ..."
$zip = [IO.Compression.ZipFile]::Open($clientZip, [IO.Compression.ZipArchiveMode]::Create)
try { [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $Exe, "horizon-client.exe", [IO.Compression.CompressionLevel]::Optimal) }
finally { $zip.Dispose() }
$clientSha = (Get-FileHash $clientZip -Algorithm SHA256).Hash.ToLower()
$clientSize = (Get-Item $clientZip).Length
}

$mirrorUrl = $null
if ($Mirror) {
  $md = Join-Path $OutDir $Version
  New-Item -ItemType Directory -Force $md | Out-Null
  $files = "SHA256SUMS", "SHA256SUMS.v2.sig", "horizon-windows-x64.zip"
  $have = @($files | Where-Object { Test-Path (Join-Path $md $_) })
  if ($have.Count -lt $files.Count) {
    # Chỉ hỏi GitHub khi thiếu tệp gương: repo horizon-rust/horizon trả 404 từ 25/11, gương đã có thì không cần.
    $gh = Invoke-RestMethod "https://api.github.com/repos/horizon-rust/horizon/releases/tags/nightly" -Headers @{ Accept = "application/vnd.github+json" }
    if ($gh.name -ne $title) { throw "GitHub đang là '$($gh.name)', không còn $title để làm gương" }
    foreach ($name in $files) {
      $a = $gh.assets | Where-Object name -eq $name
      if (-not $a) { throw "Release thiếu $name" }
      Write-Host "Tải gương $name ($([math]::Round($a.size / 1MB, 1)) MB) ..."
      Invoke-WebRequest -UseBasicParsing $a.browser_download_url -OutFile (Join-Path $md $name)
    }
  }
  # Đối chiếu SHA-256 của zip với SHA256SUMS (chữ ký thì launcher kiểm).
  $want = (Get-Content (Join-Path $md "SHA256SUMS") | Where-Object { $_ -match "horizon-windows-x64\.zip$" }) -replace '\s.*$', ''
  $got = (Get-FileHash (Join-Path $md "horizon-windows-x64.zip") -Algorithm SHA256).Hash.ToLower()
  if ($want -ne $got) { throw "Gương horizon-windows-x64.zip sai SHA-256 ($got ≠ $want)" }
  $mirrorUrl = "$BaseUrl$Version/"
}

$full = [ordered]@{}
if ($FullRun) {
  $fd = Join-Path $OutDir "full-download"
  Remove-Item -Recurse -Force $fd -ErrorAction SilentlyContinue
  New-Item -ItemType Directory -Force $fd | Out-Null
  Write-Host "Tải gói trọn bộ từ GitHub Actions (lần chạy $FullRun) ..."
  & $GhExe run download $FullRun --repo $Repo --dir $fd
  if ($LASTEXITCODE -ne 0) { throw "Tải artifact CI lỗi (gh run download)" }
  foreach ($asset in "horizon-linux-x86_64.tar.gz", "horizon-macos-arm64.zip", "horizon-macos-x64.zip") {
    $src = Get-ChildItem $fd -Recurse -File -Filter $asset | Select-Object -First 1
    if (-not $src) { Write-Warning "Lần chạy CI không có $asset — bỏ qua nền tảng này"; continue }
    $name = "luna-horizon-full-$Version-$asset"
    $dest = Join-Path $OutDir $name
    Move-Item $src.FullName $dest -Force
    $full[$asset] = [ordered]@{ url = "$BaseUrl$name"; sha256 = (Get-FileHash $dest -Algorithm SHA256).Hash.ToLower(); size = (Get-Item $dest).Length }
    Write-Host "  $asset → $name ($([math]::Round((Get-Item $dest).Length / 1MB, 1)) MB)"
  }
  Remove-Item -Recurse -Force $fd -ErrorAction SilentlyContinue
}

$manifest = [ordered]@{
  schema         = 1
  version        = $Version
  title          = $title
  forkCommit     = $clientCommit
  clientBuilt    = $clientBuilt
  # Commit fork của gói trọn bộ (mục `full`); launcher không đọc, để đối chiếu mã nguồn công khai.
  fullForkCommit = $(if ($FullRun) { $forkHead } else { $null })
  clients        = [ordered]@{ "horizon-windows-x64.zip" = [ordered]@{ url = "$BaseUrl$clientName"; sha256 = $clientSha; size = $clientSize } }
  officialMirror = $mirrorUrl
  full           = $full
}
[IO.File]::WriteAllText($mf, ($manifest | ConvertTo-Json -Depth 6), (New-Object Text.UTF8Encoding $false))
cargo run -q -p luna-core --example horizon_luna_sign -- sign $KeyFile $mf
if ($LASTEXITCODE -ne 0) { throw "Ký manifest lỗi" }
Write-Host ">>> Đã dựng $OutDir (exe nén $([math]::Round($clientSize / 1MB, 1)) MB, fork $($forkHead.Substring(0, 10)))" -ForegroundColor Green
}

if (-not $Upload) { return }
if (-not (Test-Path $Key)) { throw "Không thấy SSH key: $Key" }
$RemoteDir = "/var/www/luna/files/update/horizon"
$sshArgs = @("-i", $Key, "-o", "IdentitiesOnly=yes", "-o", "BatchMode=yes", "-o", "ConnectTimeout=20")
ssh @sshArgs "$User@$HostName" "mkdir -p $RemoteDir/$Version"
if ($LASTEXITCODE -ne 0) { throw "Không tạo được thư mục trên VPS" }
$up = @(@{ L = $clientZip; R = $clientName })
# Gói trọn bộ (macOS/Linux) có trong manifest đã dựng.
$built = Get-Content $mf -Raw -Encoding UTF8 | ConvertFrom-Json
if ($built.full) {
  foreach ($p in $built.full.PSObject.Properties) {
    $n = ($p.Value.url -split '/')[-1]
    $local = Join-Path $OutDir $n
    if ((Get-FileHash $local -Algorithm SHA256).Hash.ToLower() -ne $p.Value.sha256.ToLower()) { throw "$n không khớp SHA-256 trong manifest" }
    $up += @{ L = $local; R = $n }
  }
}
if ($Mirror) { foreach ($name in "SHA256SUMS", "SHA256SUMS.v2.sig", "horizon-windows-x64.zip") { $up += @{ L = (Join-Path $OutDir "$Version\$name"); R = "$Version/$name" } } }
foreach ($u in $up) {
  scp @sshArgs $u.L "${User}@${HostName}:$RemoteDir/$($u.R).part"
  if ($LASTEXITCODE -ne 0) { throw "scp $($u.R) lỗi" }
}
# Manifest + chữ ký đưa lên SAU CÙNG: launcher chỉ thấy bản mới khi mọi file đã sẵn sàng.
scp @sshArgs $mf "${User}@${HostName}:$RemoteDir/.luna-horizon.json.part"
if ($LASTEXITCODE -ne 0) { throw "scp manifest lỗi" }
scp @sshArgs "$mf.sig" "${User}@${HostName}:$RemoteDir/.luna-horizon.json.sig.part"
if ($LASTEXITCODE -ne 0) { throw "scp manifest lỗi" }
$mv = ($up | ForEach-Object { "mv -f '$RemoteDir/$($_.R).part' '$RemoteDir/$($_.R)'" }) -join "`n"
$remote = @"
set -e
$mv
chmod -R a+rX $RemoteDir
mv -f $RemoteDir/.luna-horizon.json.sig.part $RemoteDir/luna-horizon.json.sig
mv -f $RemoteDir/.luna-horizon.json.part $RemoteDir/luna-horizon.json
echo "published $Version"
"@
ssh @sshArgs "$User@$HostName" ($remote -replace "`r", "")
if ($LASTEXITCODE -ne 0) { throw "Lệnh trên VPS lỗi" }
Write-Host ">>> Xong: $($BaseUrl)luna-horizon.json" -ForegroundColor Green
