# Đồng bộ fork Horizon (nơi code + build: D:\Others\LunaHorizon, nhánh luna) vào thư mục horizon/ của repo này.
# Repo này dùng sparse checkout nên horizon/ không bung ra OneDrive; subtree vẫn gộp đúng vào lịch sử.
# Dùng: powershell -File scripts\sync-horizon.ps1 [-Fork D:\Others\LunaHorizon] [-Push]
param(
  [string]$Fork = "D:\Others\LunaHorizon",
  [switch]$Push
)
$ErrorActionPreference = "Stop"
Set-Location (Split-Path $PSScriptRoot -Parent)
# `git subtree pull` đòi horizon/ có trên ổ (sparse checkout đã gỡ) → merge kiểu subtree, kết quả như nhau.
git fetch $Fork luna
if ($LASTEXITCODE -ne 0) { throw "fetch fork lỗi" }
git merge -s subtree -Xsubtree=horizon --no-edit -m "Đồng bộ horizon/ từ fork (nhánh luna)" FETCH_HEAD
if ($LASTEXITCODE -ne 0) { throw "merge lỗi" }
git sparse-checkout reapply
if ($Push) { git push origin main; if ($LASTEXITCODE -ne 0) { throw "push lỗi" } }
