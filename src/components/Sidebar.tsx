"use client";

import type { CSSProperties } from "react";
import type { ArtName } from "@/lib/art";
import { useStore, type View } from "@/lib/store";
import { Art } from "./Art";
import { BrandLogo, splitBrand } from "./BrandLogo";
import s from "./layout.module.css";

/** Điều hướng, chia 3 nhóm bằng vạch mảnh (chơi / nội dung / cá nhân). */
export const NAV: { view: View; label: string; icon: ArtName }[][] = [
  [
    { view: "home", label: "Trang chủ", icon: "home" },
    { view: "instances", label: "Phiên bản", icon: "instances" },
    { view: "create", label: "Tạo phiên bản", icon: "create" },
    { view: "servers", label: "Máy chủ", icon: "servers" },
  ],
  [
    { view: "mods", label: "Mod", icon: "mods" },
    { view: "resourcepacks", label: "Resource pack", icon: "resourcepacks" },
    { view: "shaders", label: "Shader", icon: "shaders" },
  ],
  [
    { view: "wardrobe", label: "Tủ đồ", icon: "wardrobe" },
    { view: "appearance", label: "Giao diện", icon: "appearance" },
    { view: "accounts", label: "Tài khoản", icon: "accounts" },
    { view: "settings", label: "Cài đặt", icon: "settings" },
  ],
];

const THEME = {
  simple: { tag: "SIMPLE", line: "Gọn. Vát góc. Xanh trời." },
  synth80: { tag: "SYNTH 80", line: "Đêm. Neon. Pha lê." },
  cute: { tag: "CUTE", line: "Hồng. Kẹo ngọt. Mây trôi." },
} as const;

/**
 * Cột điều hướng bên PHẢI (bố cục Synth 80 / ATLauncher): logo + wordmark, các mục có icon minh hoạ,
 * rê chuột thì nền trượt vào và chữ cuộn lên; dưới cùng là thẻ chế độ giao diện (bấm → tab Giao diện).
 */
export function Sidebar() {
  const { view, setView, brand, instances, mode } = useStore();
  const [w1, w2] = splitBrand(brand.name);
  const theme = THEME[mode];
  return (
    <aside className={s.rail}>
      <button className={s.brand} onClick={() => setView("home")} aria-label={`${brand.name} — Trang chủ`}>
        <BrandLogo className={s.brandLogo} />
        <span className={s.wordmark} style={{ "--wm-len": w1.length } as CSSProperties}>
          <b>{w1}</b>
          {w2 && <small>{w2}</small>}
        </span>
      </button>
      <span className={s.railLabel}>Không gian của bạn</span>
      <nav className={s.nav} aria-label="Điều hướng">
        {NAV.map((group, gi) => (
          <div key={gi} className={s.navGroup}>
            {group.map(({ view: v, label, icon }) => (
              <button
                key={v}
                className={s.navItem}
                aria-current={view === v ? "page" : undefined}
                onClick={() => setView(v)}
              >
                <Art name={icon} size={26} className={s.navIcon} />
                <span className={s.roll}>
                  <span>{label}</span>
                  <span aria-hidden>{label}</span>
                </span>
                {v === "instances" && instances.length > 0 && <span className={s.count}>{instances.length}</span>}
              </button>
            ))}
          </div>
        ))}
      </nav>
      <button className={s.themeCard} onClick={() => setView("appearance")} title="Đổi giao diện">
        <span className={s.themeTag}>
          GIAO DIỆN <i>/</i> {theme.tag}
        </span>
        <span className={s.themeLine}>{theme.line}</span>
        <span className={s.eq} aria-hidden>
          {Array.from({ length: 18 }, (_, i) => (
            <i key={i} style={{ animationDelay: `${-((i * 37) % 11) * 0.13}s` }} />
          ))}
        </span>
      </button>
    </aside>
  );
}
