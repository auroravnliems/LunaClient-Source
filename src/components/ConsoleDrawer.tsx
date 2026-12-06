"use client";

import { ClipboardCopy, FolderOpen, Square, X } from "lucide-react";
import { useEffect, useRef } from "react";
import { api } from "@/lib/api";
import { useStore } from "@/lib/store";
import s from "./chrome.module.css";

/** Ngăn log game trượt lên từ đáy vùng nội dung. */
export function ConsoleDrawer() {
  const { consoleFor, setConsoleFor, logs, instances, launches, stop, toast } = useStore();
  const body = useRef<HTMLDivElement>(null);
  const lines = consoleFor ? (logs[consoleFor] ?? []) : [];
  const inst = instances.find((i) => i.id === consoleFor);

  // Tự cuộn xuống cuối khi có dòng mới, trừ khi người dùng đang cuộn lên đọc.
  useEffect(() => {
    const el = body.current;
    if (el && el.scrollHeight - el.scrollTop - el.clientHeight < 80) el.scrollTop = el.scrollHeight;
  }, [lines.length]);

  if (!consoleFor) return null;
  const running = launches[consoleFor]?.phase === "running";

  return (
    <section className={s.console} aria-label="Console">
      <div className={s.consoleHead}>
        <div className="grow">
          <span className="eyebrow">Console · {lines.length} dòng</span>
          <strong className="truncate">Log game · {inst?.name ?? consoleFor}</strong>
        </div>
        <button
          className="btn btn-sm"
          onClick={() => {
            navigator.clipboard.writeText(lines.map((l) => l.line).join("\n"));
            toast("success", "Đã sao chép log");
          }}
        >
          <ClipboardCopy /> Sao chép
        </button>
        <button className="btn btn-sm" onClick={() => api.openInstanceFolder(consoleFor, "logs")}>
          <FolderOpen /> Thư mục log
        </button>
        {running && (
          <button className="btn btn-sm btn-danger" onClick={() => stop(consoleFor)}>
            <Square /> Tắt game
          </button>
        )}
        <button className="btn btn-ghost btn-icon btn-sm" aria-label="Đóng" onClick={() => setConsoleFor(null)}>
          <X />
        </button>
      </div>
      <div className={s.consoleBody} ref={body}>
        {lines.length === 0 && <span className={s.consoleEmpty}>Chưa có log. Log sẽ hiện ở đây khi game chạy.</span>}
        {lines.map((l, i) => (
          <div
            key={i}
            className={l.error || /\b(ERROR|FATAL)\b/.test(l.line) ? s.logErr : /\bWARN\b/.test(l.line) ? s.logWarn : undefined}
          >
            {l.line}
          </div>
        ))}
      </div>
    </section>
  );
}
