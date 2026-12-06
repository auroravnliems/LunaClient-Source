"use client";

import { useStore } from "@/lib/store";

/** Ảnh logo theo `settings.moon` ("" = theo chủ đề: Simple → trăng pha lê xanh, Synth 80 → trăng pha lê Synth, Cute → hồng–cyan). */
export function moonUrl(moon: string, mode: string): string {
  const id = moon || (mode === "synth80" ? "synth" : mode === "simple" ? "crystal" : "cute_pink_cyan");
  return id === "synth" ? "/synth/brand/crystal.webp" : `/ui/brand/moon_${id}.webp`;
}

/** Logo mặt trăng: chọn ở tab Giao diện. */
export function BrandLogo(props: { className?: string; dragRegion?: boolean }) {
  const { settings, mode } = useStore();
  return (
    <img
      className={props.className}
      src={moonUrl(settings?.moon ?? "", mode)}
      alt=""
      draggable={false}
      data-tauri-drag-region={props.dragRegion || undefined}
    />
  );
}

/** Tách tên client thành 2 dòng wordmark: "LunaClient" → ["LUNA", "CLIENT"]. */
export function splitBrand(name: string): [string, string] {
  const m = /^(.+?)(client)$/i.exec(name);
  return m ? [m[1].toUpperCase(), m[2].toUpperCase()] : [name.toUpperCase(), ""];
}
