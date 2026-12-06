#!/usr/bin/env bash
# Kiểm thử lõi launcher trên Linux thật (chạy BÊN TRONG container build, xem build-linux.ps1 -Smoke):
#  1. cargo test lõi
#  2. devrun: tải Java Linux chính chủ + Fabric 1.21.11 + thư viện/asset + mod LunaClient, MỞ GAME THẬT trên màn hình ảo
#     (Xvfb + Mesa llvmpipe) — mod tự chụp màn hình chính / Multiplayer rồi thoát. Ảnh chép ra /out/shots.
set -euo pipefail
apt-get update -qq
apt-get install -y -qq --no-install-recommends xvfb xauth libgl1 libgl1-mesa-dri libxtst6 libxi6 libxrender1 libxxf86vm1 >/dev/null
cd /src
cargo test -p luna-core 2>&1 | grep -E "test result|FAILED|panicked" || true
cargo build -q -p luna-core --example devrun
ROOT=/target/smoke-root
xvfb-run -a -s "-screen 0 1280x720x24" /target/debug/examples/devrun "$ROOT" 2>&1 \
  | grep -vE "^\s+\[stderr\]" | grep -E "DevShot|Exception|ERROR|Đã cài|Ảnh chụp|java|Java" | head -40 || true
mkdir -p /out/shots
cp -v "$ROOT"/instances/*/minecraft/screenshots/lunaclient-*.png /out/shots/ 2>/dev/null || echo "KHÔNG có ảnh chụp"
