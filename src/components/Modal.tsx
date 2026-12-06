"use client";

import { X } from "lucide-react";
import { useEffect, type ReactNode } from "react";
import s from "./chrome.module.css";

/**
 * Hộp thoại: khung vát hai góc, nhãn phụ nhỏ + tiêu đề có hình thoi nhấn, thân cuộn được, hàng nút dưới.
 */
export function Modal({
  title,
  eyebrow,
  onClose,
  children,
  footer,
  wide,
  className,
}: {
  title: ReactNode;
  eyebrow?: ReactNode;
  onClose: () => void;
  children: ReactNode;
  footer?: ReactNode;
  wide?: boolean;
  className?: string;
}) {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  return (
    <div className={s.overlay} onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className={`${s.dialog} ${wide ? s.dialogWide : ""} ${className ?? ""}`} role="dialog" aria-modal>
        <span className={`cross ${s.crossTl}`} aria-hidden />
        <span className={`cross ${s.crossBr}`} aria-hidden />
        <div className={s.modal}>
          <div className={s.modalHead}>
            <div className="grow">
              <span className="eyebrow">{eyebrow ?? "Hộp thoại"}</span>
              <h2>{title}</h2>
            </div>
            <button className="btn btn-ghost btn-icon btn-sm" aria-label="Đóng" onClick={onClose}>
              <X />
            </button>
          </div>
          <div className={s.modalBody}>{children}</div>
          {footer && <div className={s.modalFoot}>{footer}</div>}
        </div>
      </div>
    </div>
  );
}
