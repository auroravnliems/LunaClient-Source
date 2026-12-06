import type { NextConfig } from "next";

// Tauri nhúng giao diện dạng file tĩnh, nên xuất static và tắt tối ưu ảnh phía server.
const nextConfig: NextConfig = {
  output: "export",
  images: { unoptimized: true },
  reactStrictMode: true,
  devIndicators: false,
};

export default nextConfig;
