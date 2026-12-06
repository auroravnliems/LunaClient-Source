"use client";

import type { CSSProperties } from "react";
import { ICONS, artUrl, type ArtName } from "@/lib/art";
import { useStore } from "@/lib/store";

/**
 * Icon theo vai trò (lib/art.ts ICONS): Synth 80 = pha lê, Cute = icon minh hoạ kit,
 * Simple = glyph nét một màu trong ô vát (phong cách ShunguangDecor). Kích thước luôn là số nguyên px để ảnh nét.
 */
export function Art({ name, size = 24, className }: { name: ArtName; size?: number; className?: string }) {
  const { mode } = useStore();
  if (mode === "simple") {
    const url = `url("/ui/glyph/${ICONS[name].glyph}.svg")`;
    const g = Math.round(size * (size >= 40 ? 0.5 : 0.62));
    return (
      <span
        className={className ? `art art-glyph ${className}` : "art art-glyph"}
        style={{ width: size, height: size, "--c": `${Math.max(4, Math.round(size * 0.22))}px` } as CSSProperties}
        aria-hidden
      >
        <span className="glyph" style={{ width: g, height: g, WebkitMaskImage: url, maskImage: url }} />
      </span>
    );
  }
  return (
    <img
      className={className ? `art ${className}` : "art"}
      src={artUrl(name, mode)}
      width={size}
      height={size}
      alt=""
      aria-hidden
      draggable={false}
    />
  );
}
