"use client";

import { useEffect, useRef, type ReactNode } from "react";
import type { ArtName } from "@/lib/art";
import { cx } from "@/lib/format";
import { Art } from "./Art";
import s from "./page.module.css";

/**
 * Khung trang chung (kiểu web miHoYo): chữ Latin khổng lồ chỉ có viền trôi ngược chiều cuộn, nhãn phụ có vạch dẫn,
 * tiêu đề có khối màu quét qua khi vào trang, hành động bên phải. Nội dung là các khối con trượt lên lần lượt (globals.css .page).
 */
export function Page({
  word,
  eyebrow,
  title,
  sub,
  icon,
  actions,
  children,
  className,
}: {
  /** Chữ nền Latin (không dấu) — vd. "LIBRARY". */
  word: string;
  eyebrow: ReactNode;
  title: ReactNode;
  sub?: ReactNode;
  icon?: ArtName;
  actions?: ReactNode;
  children: ReactNode;
  className?: string;
}) {
  const ref = useRef<HTMLDivElement>(null);

  // Chữ nền trôi theo cuộn: chỉ đặt biến --sy (transform tính trong CSS), gộp theo khung hình.
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    let frame = 0;
    const on = () => {
      if (frame) return;
      frame = requestAnimationFrame(() => {
        frame = 0;
        el.style.setProperty("--sy", String(Math.min(el.scrollTop, 800)));
      });
    };
    el.addEventListener("scroll", on, { passive: true });
    return () => {
      cancelAnimationFrame(frame);
      el.removeEventListener("scroll", on);
    };
  }, []);

  return (
    <div className={cx("page", className)} ref={ref}>
      <header className={s.head}>
        <span className={s.bigword} aria-hidden>
          {word}
        </span>
        {icon && <Art name={icon} size={52} className={s.icon} />}
        <div className={s.text}>
          <span className="eyebrow">{eyebrow}</span>
          <h1 className={s.title}>
            <span className={s.wh}>
              <span className={s.wt}>{title}</span>
            </span>
          </h1>
          {sub && <p className={s.sub}>{sub}</p>}
        </div>
        {actions && <div className={s.actions}>{actions}</div>}
      </header>
      {children}
    </div>
  );
}
