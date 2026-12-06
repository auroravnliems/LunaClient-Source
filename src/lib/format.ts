import type { Loader } from "./api";

export const loaderLabel: Record<Loader, string> = {
  vanilla: "Vanilla",
  fabric: "Fabric",
  quilt: "Quilt",
  forge: "Forge",
  neoforge: "NeoForge",
  horizon: "Horizon",
};

export const stageLabel: Record<string, string> = {
  version: "Đang đọc phiên bản",
  java: "Đang tải Java",
  loader: "Đang cài loader",
  processors: "Đang vá file game",
  libraries: "Đang tải thư viện",
  assets: "Đang tải tài nguyên",
  scan: "Đang quét mod",
  modpack: "Đang tải gói mod",
  anticheat: "Đang kiểm tra mod",
  horizon: "Đang tải Horizon",
  "horizon-prepare": "Đang chuẩn bị tài nguyên Horizon",
  server: "Đang tải server jar",
};

export function compactNumber(n: number): string {
  return new Intl.NumberFormat("vi-VN", { notation: "compact", maximumFractionDigits: 1 }).format(n);
}

export function fileSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(0)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

export function playTime(secs: number): string {
  if (secs < 60) return "chưa chơi";
  const h = Math.floor(secs / 3600);
  const m = Math.floor((secs % 3600) / 60);
  return h > 0 ? `${h} giờ ${m} phút` : `${m} phút`;
}

export function relativeTime(iso: string | null): string {
  if (!iso) return "chưa chơi lần nào";
  const diff = (Date.now() - new Date(iso).getTime()) / 1000;
  if (diff < 60) return "vừa xong";
  if (diff < 3600) return `${Math.floor(diff / 60)} phút trước`;
  if (diff < 86400) return `${Math.floor(diff / 3600)} giờ trước`;
  if (diff < 86400 * 30) return `${Math.floor(diff / 86400)} ngày trước`;
  return new Date(iso).toLocaleDateString("vi-VN");
}

/** Ghép class có điều kiện. */
export function cx(...parts: (string | false | null | undefined)[]): string {
  return parts.filter(Boolean).join(" ");
}
