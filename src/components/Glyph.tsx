import type { CSSProperties } from "react";

/** Tên glyph có trong bộ asset (public/ui/glyph/*.svg, copy bằng scripts/copy-asset-kit.py). */
export type GlyphName =
  | "book" | "plus" | "list" | "grid" | "mods" | "image" | "sun" | "star" | "server" | "profile" | "settings"
  | "folder" | "refresh" | "monitor" | "check" | "close" | "search" | "download" | "upload" | "trash" | "play"
  | "chevron_down" | "chevron_left" | "chevron_right" | "friends" | "shirt" | "cape" | "info" | "warning"
  | "lock" | "unlock" | "chat" | "bell" | "home" | "moon" | "heart" | "edit" | "save" | "sync" | "shield"
  | "minus" | "bolt" | "eye" | "logout" | "gamepad" | "diamond" | "key" | "trophy" | "crown";

/**
 * Glyph một màu của bộ asset Luna/Tachyon: SVG nét trắng dùng làm mask, màu = currentColor (theo theme như chữ).
 * Cỡ mặc định 1em; chỉnh bằng prop size hoặc CSS (width/height) như icon lucide.
 */
export function Glyph({ name, size, className, style }: { name: GlyphName; size?: number; className?: string; style?: CSSProperties }) {
  const url = `url("/ui/glyph/${name}.svg")`;
  return (
    <span
      aria-hidden
      className={className ? `glyph ${className}` : "glyph"}
      style={{ WebkitMaskImage: url, maskImage: url, ...(size ? { width: size, height: size } : null), ...style }}
    />
  );
}
