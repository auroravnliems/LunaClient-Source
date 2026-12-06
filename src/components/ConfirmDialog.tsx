"use client";

import { useEffect, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { AURORA } from "@/lib/art";
import { useStore } from "@/lib/store";
import { Modal } from "./Modal";
import s from "./chrome.module.css";

/**
 * Hộp thoại xác nhận trong giao diện launcher (thay hộp thoại hệ thống của Windows): Aurora lo lắng đứng cạnh lời nhắn
 * ở chế độ Cute, simple chỉ có chữ. Nút xác nhận chờ `onConfirm` xong mới đóng.
 */
export function ConfirmDialog({
  title,
  children,
  confirmLabel,
  cancelLabel = "Giữ lại",
  danger,
  onConfirm,
  onClose,
}: {
  title: ReactNode;
  children: ReactNode;
  confirmLabel: string;
  cancelLabel?: string;
  danger?: boolean;
  onConfirm: () => Promise<void> | void;
  onClose: () => void;
}) {
  const { mode } = useStore();
  const [busy, setBusy] = useState(false);
  // Gắn vào body: thẻ chứa nút (vd. thẻ phiên bản) có thể có transform khi rê chuột → position: fixed bị lệch.
  const [host, setHost] = useState<HTMLElement | null>(null);
  useEffect(() => setHost(document.body), []);
  const art = mode === "cute" ? AURORA.worry : null;

  const confirm = async () => {
    setBusy(true);
    try {
      await onConfirm();
    } finally {
      setBusy(false);
      onClose();
    }
  };

  if (!host) return null;
  return createPortal(
    <Modal
      title={title}
      eyebrow={danger ? "Cần xác nhận" : "Xác nhận"}
      onClose={() => !busy && onClose()}
      className={art ? s.confirmArt : undefined}
      footer={
        <>
          <button className="btn btn-ghost" onClick={onClose} disabled={busy} autoFocus>
            {cancelLabel}
          </button>
          <button className={`btn ${danger ? "btn-danger" : "btn-primary"}`} onClick={() => void confirm()} disabled={busy}>
            {busy && <span className="spinner" />} {confirmLabel}
          </button>
        </>
      }
    >
      <div className={s.confirm}>
        {art && <img className={s.confirmEmote} src={art} alt="" draggable={false} />}
        <div className={s.confirmText}>{children}</div>
      </div>
    </Modal>,
    host,
  );
}
