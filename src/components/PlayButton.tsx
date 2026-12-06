"use client";

import { Play, Plus, Square, UserPlus } from "lucide-react";
import type { CSSProperties, ReactNode } from "react";
import type { Instance } from "@/lib/api";
import { cx, fileSize, stageLabel } from "@/lib/format";
import { useStore } from "@/lib/store";
import s from "./play.module.css";

/**
 * Nút CHƠI: bản lớn là nút 2 tầng chữ kiểu miHoYo (nhãn Latin nhỏ + chữ Việt lớn + mũi tên ››› chạy),
 * tự đổi thành thanh tiến độ khi đang tải, thành "Đang chơi" + nút tắt khi game chạy. `compact` = nút nhỏ trong thẻ.
 */
export function PlayButton({ instance, server, compact }: { instance: Instance | null; server?: string; compact?: boolean }) {
  const { account, launches, play, stop, setView, setConsoleFor } = useStore();
  const info = instance ? launches[instance.id] : undefined;

  const big = (sub: string, label: string, onClick: () => void, icon?: ReactNode) =>
    compact ? (
      <button className={cx("btn btn-sm btn-primary", s.compact)} onClick={onClick}>
        {icon} {label}
      </button>
    ) : (
      <button className={cx("jb", s.big)} onClick={onClick}>
        <b>{label}</b>
        <i>{sub}</i>
        <span className="chev" aria-hidden>
          <span>›››</span>
        </span>
      </button>
    );

  if (!instance) return big("NEW INSTANCE", "Tạo phiên bản", () => setView("create"), <Plus />);
  if (!account) return big("SIGN IN", "Thêm tài khoản", () => setView("accounts"), <UserPlus />);

  if (info?.phase === "preparing") {
    const pct = info.total ? Math.round(((info.done ?? 0) / info.total) * 100) : 0;
    const known = !!info.total && info.total > 1;
    // Horizon / server jar: done/total tính bằng byte → hiện thêm dung lượng.
    const bytes = known && (info.stage === "horizon" || info.stage === "server");
    const bar = (
      <button
        className={cx(s.busy, compact && s.busySm)}
        style={{ "--p": known ? pct / 100 : 0 } as CSSProperties}
        data-indeterminate={!known}
        disabled
        aria-live="polite"
      >
        <span className={s.fill} />
        <span className={s.label}>
          <span className="spinner" />
          <span className="truncate">
            {stageLabel[info.stage ?? ""] ?? "Đang chuẩn bị"}
            {bytes ? ` · ${fileSize(info.done ?? 0)} / ${fileSize(info.total ?? 0)}` : ""}
          </span>
          {known && <b className={s.pct}>{pct}%</b>}
        </span>
      </button>
    );
    if (compact || !info.detail) return bar;
    return (
      <div className={s.busyWrap}>
        {bar}
        <small className={s.detail} title={info.detail}>
          {info.detail}
        </small>
      </div>
    );
  }
  if (info?.phase === "running") {
    return (
      <div className={cx(s.runningWrap, compact && s.runningSm)}>
        <button className={s.running} onClick={() => setConsoleFor(instance.id)} title="Xem log">
          <span className={s.pulse} /> Đang chơi
        </button>
        <button className={s.stop} title="Tắt game" aria-label="Tắt game" onClick={() => stop(instance.id)}>
          <Square />
        </button>
      </div>
    );
  }
  return big(server ? "JOIN SERVER" : "START GAME", server ? "Vào server" : "Chơi", () => play(instance.id, server), <Play />);
}
