# Môi trường build gói Linux của LunaClient (.deb, .rpm, .AppImage).
# Dựa trên Ubuntu 22.04 (glibc 2.35) để gói chạy được cả trên distro cũ hơn bản build mới nhất.
# Dùng bởi scripts/build-linux.ps1 — build trên VPS trong Docker, không cài gì lên máy chủ thật.
FROM ubuntu:22.04

ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install -y --no-install-recommends \
      build-essential pkg-config curl wget file ca-certificates git xz-utils \
      libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev libssl-dev \
      patchelf rpm cmake clang \
    && rm -rf /var/lib/apt/lists/*

# Node giống máy dev (Next.js 16 cần Node ≥ 20.9).
RUN curl -fsSL https://deb.nodesource.com/setup_24.x | bash - \
    && apt-get install -y --no-install-recommends nodejs \
    && rm -rf /var/lib/apt/lists/*

# Rust ghim đúng bản đang dùng trên Windows.
ENV RUSTUP_HOME=/opt/rustup CARGO_HOME=/opt/cargo PATH=/opt/cargo/bin:$PATH
RUN curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain 1.99.1 --no-modify-path

# rust-toolchain.toml của repo ghim bản Windows MSVC → ghi đè; target-dir trong .cargo/config.toml là đường dẫn Windows → ghi đè.
# linuxdeploy/appimagetool là AppImage: container không có FUSE nên cho chúng tự giải nén để chạy.
ENV RUSTUP_TOOLCHAIN=1.99.1 CARGO_TARGET_DIR=/target APPIMAGE_EXTRACT_AND_RUN=1 NEXT_TELEMETRY_DISABLED=1
WORKDIR /src
