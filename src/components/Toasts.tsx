"use client";

import { CircleAlert, CircleCheck, Info, TriangleAlert, X } from "lucide-react";
import type { CSSProperties } from "react";
import { useStore } from "@/lib/store";
import s from "./chrome.module.css";

const ICON = {
  success: CircleCheck,
  error: CircleAlert,
  warning: TriangleAlert,
  info: Info,
};
const LABEL = { success: "Hoàn tất", error: "Có lỗi", warning: "Lưu ý", info: "Thông báo" } as const;

/** Thông báo góc phải dưới: khung vát, vạch màu theo loại, vạch đếm ngược thời gian tự tắt (chỉ transform). */
export function Toasts() {
  const { toasts, dismiss } = useStore();
  return (
    <div className={s.toasts} aria-live="polite">
      {toasts.map((t) => {
        const Icon = ICON[t.kind];
        return (
          <div key={t.id} className={s.toast} data-kind={t.kind}>
            <Icon className={s.toastIcon} />
            <div className={s.toastText}>
              <span className={s.toastLabel}>{LABEL[t.kind]}</span>
              {t.text}
              {t.action && (
                <div className={s.toastAction}>
                  <button
                    className="btn btn-sm btn-primary"
                    onClick={() => {
                      t.action?.run();
                      dismiss(t.id);
                    }}
                  >
                    {t.action.label}
                  </button>
                  {t.action2 && (
                    <button
                      className="btn btn-sm"
                      onClick={() => {
                        t.action2?.run();
                        dismiss(t.id);
                      }}
                    >
                      {t.action2.label}
                    </button>
                  )}
                </div>
              )}
            </div>
            <button className={s.toastClose} aria-label="Đóng" onClick={() => dismiss(t.id)}>
              <X size={14} />
            </button>
            {t.ttl && <span className={s.toastTimer} style={{ "--ttl": `${t.ttl}ms` } as CSSProperties} />}
          </div>
        );
      })}
    </div>
  );
}
