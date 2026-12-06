#!/usr/bin/env bash
# Chạy BÊN TRONG container (xem Dockerfile). Kết quả chép ra /out.
set -euo pipefail
cd /src
npm ci --no-audit --no-fund
# Không ký trong container: khoá ký cập nhật KHÔNG được rời máy Windows. build-linux.ps1 ký sau khi tải về.
npx tauri build --bundles deb,rpm,appimage --config '{"bundle":{"createUpdaterArtifacts":false}}'
B=/target/release/bundle
rm -rf /out/*
cp -v "$B"/deb/*.deb "$B"/rpm/*.rpm "$B"/appimage/*.AppImage /out/
chmod 644 /out/*
ls -la /out
