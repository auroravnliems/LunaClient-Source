"use client";

import { Copy, Pin, Signal, Users } from "lucide-react";
import type { PresetServer } from "@/lib/api";
import { useStore } from "@/lib/store";
import { useServerStatus } from "@/lib/useServerStatus";
import { PlayButton } from "./PlayButton";
import s from "./server.module.css";

/**
 * Thẻ máy chủ cài sẵn: ảnh server, tên + chip (ghim / số người / ping), MOTD, nút Vào server.
 */
export function ServerCard({ server, large }: { server: PresetServer; large?: boolean }) {
  const { selected, toast } = useStore();
  const { status, error, loading } = useServerStatus(server.address);
  const online = !!status;

  return (
    <article className={`card hov ${s.card} ${large ? s.large : ""}`}>
      <div className={s.icon} data-online={online}>
        {status?.favicon ? <img src={status.favicon} alt="" /> : <span>{server.name.slice(0, 1)}</span>}
      </div>
      <div className={s.info}>
        <div className={s.titleRow}>
          <strong className="truncate">{server.name}</strong>
          <span className="chip chip-accent" title="Luôn nằm đầu danh sách Multiplayer trong game">
            <Pin /> Ghim
          </span>
        </div>
        <p className={s.motd}>{status?.motd || server.description || server.address}</p>
        <div className={s.stats}>
          {status ? (
            <span className={s.stat} data-ok>
              <Users /> <b>{status.online}</b>/{status.max}
            </span>
          ) : loading ? (
            <span className={s.stat}>
              <span className="spinner" style={{ width: 10, height: 10 }} /> Đang kiểm tra
            </span>
          ) : (
            <span className={s.stat} data-off title={error ?? undefined}>
              Ngoại tuyến
            </span>
          )}
          {status && (
            <span className={s.stat}>
              <Signal /> <b>{status.latencyMs}</b>ms
            </span>
          )}
          {large && (
            <button
              className={s.address}
              title="Sao chép địa chỉ"
              onClick={() => navigator.clipboard.writeText(server.address).then(() => toast("success", "Đã sao chép địa chỉ"))}
            >
              {server.address} <Copy />
            </button>
          )}
        </div>
      </div>
      <div className={s.action}>
        <PlayButton instance={selected} server={server.address} compact={!large} />
      </div>
    </article>
  );
}
