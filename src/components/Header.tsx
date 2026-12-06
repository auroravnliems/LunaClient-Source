"use client";

import { getCurrentWindow } from "@tauri-apps/api/window";
import { Copy, Minus, Moon, Square, Sun, X } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { inTauri } from "@/lib/api";
import { useStore } from "@/lib/store";
import { BrandLogo } from "./BrandLogo";
import { NAV } from "./Sidebar";
import s from "./layout.module.css";

const MODE_LABEL = { simple: "SIMPLE", synth80: "SYNTH 80", cute: "CUTE" } as const;

/** Thanh tiêu đề (vùng kéo cửa sổ): tên client / chế độ, vị trí hiện tại, trạng thái đang chơi, nút cửa sổ. */
export function Header() {
  const { view, instances, launches, setConsoleFor, brand, mode, settings, updateSettings } = useStore();
  const light = settings.themeShade === "light";
  const [maximized, setMaximized] = useState(false);
  const win = useMemo(() => (inTauri ? getCurrentWindow() : null), []);

  useEffect(() => {
    if (!win) return;
    win
      .isMaximized()
      .then(setMaximized)
      .catch(() => {});
    const un = win.onResized(() =>
      win
        .isMaximized()
        .then(setMaximized)
        .catch(() => {}),
    );
    return () => {
      un.then((f) => f());
    };
  }, [win]);

  const label = NAV.flatMap((g) => g).find((i) => i.view === view)?.label ?? "";
  const running = instances.find((i) => launches[i.id]?.phase === "running");

  return (
    <header className={s.titlebar} data-tauri-drag-region>
      <BrandLogo className={s.titleLogo} dragRegion />
      <span className={s.titleBrand} data-tauri-drag-region>
        {brand.name.toUpperCase()} <i>/</i> {MODE_LABEL[mode]}
      </span>
      <span className={s.crumb} data-tauri-drag-region>
        {label}
      </span>
      <div className="grow" data-tauri-drag-region />
      {running && (
        <button className={s.playing} onClick={() => setConsoleFor(running.id)} title="Xem log">
          <span className={s.liveDot} /> Đang chơi <b>{running.name}</b>
        </button>
      )}
      <button
        className={s.shadeBtn}
        onClick={() => void updateSettings({ themeShade: light ? "dark" : "light" })}
        title={light ? "Chuyển sang nền tối" : "Chuyển sang nền sáng"}
        aria-label={light ? "Chuyển sang nền tối" : "Chuyển sang nền sáng"}
      >
        <span className={s.shadeIcons} data-light={light}>
          <Sun />
          <Moon />
        </span>
        {light ? "Sáng" : "Tối"}
      </button>
      <div className={s.winBtns}>
        <button aria-label="Thu nhỏ" onClick={() => win?.minimize()}>
          <Minus />
        </button>
        <button aria-label={maximized ? "Thu về" : "Phóng to"} onClick={() => win?.toggleMaximize()}>
          {maximized ? <Copy style={{ transform: "scaleX(-1)" }} /> : <Square />}
        </button>
        <button aria-label="Đóng" className={s.close} onClick={() => win?.close()}>
          <X />
        </button>
      </div>
    </header>
  );
}
