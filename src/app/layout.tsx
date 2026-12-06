import type { Metadata } from "next";
import localFont from "next/font/local";
import "./globals.css";

// Chữ giao diện: Be Vietnam Pro (đủ dấu tiếng Việt) — bộ Synth 80 Crystal V2, cắt còn Latin + tiếng Việt (scripts/copy-synth80.py).
const text = localFont({
  src: [
    { path: "./fonts/be-vietnam-pro-400.woff2", weight: "400", style: "normal" },
    { path: "./fonts/be-vietnam-pro-500.woff2", weight: "500", style: "normal" },
    { path: "./fonts/be-vietnam-pro-600.woff2", weight: "600 800", style: "normal" },
  ],
  variable: "--font-text",
  display: "swap",
});

// Luna Synth Display (= Oxanium, OFL): KHÔNG có dấu tiếng Việt → chỉ dùng cho wordmark, chữ Latin trang trí và số.
const display = localFont({
  src: [
    { path: "./fonts/luna-synth-display-600.woff2", weight: "600", style: "normal" },
    { path: "./fonts/luna-synth-display-700.woff2", weight: "700 800", style: "normal" },
  ],
  variable: "--font-latin",
  display: "swap",
});

export const metadata: Metadata = {
  title: "LunaClient",
};

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="vi" data-mode="synth80" data-shade="dark" className={`${text.variable} ${display.variable}`} suppressHydrationWarning>
      <body>{children}</body>
    </html>
  );
}
