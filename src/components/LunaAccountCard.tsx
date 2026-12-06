"use client";

import { Link2, LogOut, Unlink } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { api, errorText, type LunaAccountState } from "@/lib/api";
import { useStore } from "@/lib/store";
import s from "./lunaAccount.module.css";

/** Logo Discord (đơn sắc, theo màu chữ). */
function DiscordMark() {
  return (
    <svg viewBox="0 0 24 24" width="18" height="18" aria-hidden fill="currentColor">
      <path d="M20.3 4.4A19.6 19.6 0 0 0 15.4 3l-.6 1.3a18.2 18.2 0 0 0-5.6 0L8.6 3a19.5 19.5 0 0 0-4.9 1.4C.6 9.1-.3 13.6.1 18.1a19.8 19.8 0 0 0 6 3l1.3-2.1a12.8 12.8 0 0 1-2-1l.5-.4a14 14 0 0 0 12.2 0l.5.4c-.6.4-1.3.7-2 1l1.3 2.1a19.7 19.7 0 0 0 6-3c.5-5.2-.8-9.7-3.6-13.7ZM8 15.4c-1.2 0-2.2-1.1-2.2-2.4S6.8 10.6 8 10.6s2.2 1.1 2.2 2.4-1 2.4-2.2 2.4Zm8 0c-1.2 0-2.2-1.1-2.2-2.4s1-2.4 2.2-2.4 2.2 1.1 2.2 2.4-1 2.4-2.2 2.4Z" />
    </svg>
  );
}

/**
 * Tài khoản LunaClient (tuỳ chọn): đăng nhập Discord để sở hữu / đăng / chia sẻ cosmetics và LunaClient+.
 * Không đăng nhập vẫn chơi bình thường. Ẩn hẳn khi máy chủ chưa bật đăng nhập Discord.
 */
export function LunaAccountCard() {
  const { toast, accounts } = useStore();
  const [st, setSt] = useState<LunaAccountState | null>(null);
  const [busy, setBusy] = useState<"login" | "link" | "logout" | null>(null);
  const selectedId = accounts.find((a) => a.selected)?.id ?? null;

  const load = useCallback((refresh: boolean) => {
    api
      .lunaAccountState(refresh)
      .then(setSt)
      .catch(() => setSt(null));
  }, []);
  // Mở tab: hỏi máy chủ một lần; đổi tài khoản Minecraft đang chọn thì tính lại "đã gắn chưa" từ bản lưu.
  useEffect(() => load(true), [load]);
  useEffect(() => load(false), [load, selectedId]);

  const run = async (kind: "login" | "link" | "logout", fn: () => Promise<unknown>, ok?: string) => {
    setBusy(kind);
    try {
      await fn();
      if (ok) toast("success", ok);
    } catch (e) {
      const msg = errorText(e);
      if (msg !== "Đã huỷ đăng nhập") toast("error", msg);
    } finally {
      setBusy(null);
      load(false);
    }
  };

  if (!st || (!st.available && !st.account)) return null;
  const acc = st.account;

  return (
    <section className={`card panel ${s.card}`}>
      <div className="sec-head">
        <h2 className="section-title">
          Tài khoản LunaClient <small>/ tuỳ chọn</small>
        </h2>
        {acc?.plus && <span className={s.plus}>LunaClient+</span>}
      </div>

      {!acc ? (
        <div className={s.signedOut}>
          <p className="faint">
            Không bắt buộc — vẫn chơi bình thường. Đăng nhập bằng Discord để sở hữu, tự tạo và chia sẻ cosmetics, giữ đồ khi
            đổi tài khoản Minecraft.
          </p>
          {busy === "login" ? (
            <div className={s.waiting}>
              <span className="spinner" aria-hidden />
              <span>Đang chờ bạn bấm Đồng ý trên Discord (trình duyệt vừa mở)…</span>
              <button className="btn btn-sm" onClick={() => void api.lunaAccountLoginCancel()}>
                Huỷ
              </button>
            </div>
          ) : (
            <button
              className={`btn ${s.discord}`}
              disabled={busy !== null}
              onClick={() => void run("login", () => api.lunaAccountLogin(), "Đã đăng nhập tài khoản LunaClient")}
            >
              <DiscordMark /> Đăng nhập bằng Discord
            </button>
          )}
        </div>
      ) : (
        <div className={s.signedIn}>
          <div className={s.who}>
            {acc.avatarUrl ? (
              <img className={s.avatar} src={acc.avatarUrl} alt="" draggable={false} />
            ) : (
              <span className={s.avatar} aria-hidden>
                {acc.name.slice(0, 1).toUpperCase()}
              </span>
            )}
            <div className={s.whoText}>
              <strong>{acc.name}</strong>
              <small className="faint">Discord · {acc.links.length} tài khoản Minecraft đã gắn</small>
            </div>
            <button
              className="btn btn-sm"
              disabled={busy !== null}
              onClick={() => void run("logout", () => api.lunaAccountLogout(), "Đã đăng xuất tài khoản LunaClient")}
            >
              <LogOut size={14} /> Đăng xuất
            </button>
          </div>

          {acc.links.length > 0 && (
            <ul className={s.links}>
              {acc.links.map((l) => (
                <li key={l.uuid}>
                  <span className={s.mcHead} aria-hidden>
                    {l.name.slice(0, 1).toUpperCase()}
                  </span>
                  <span>{l.name}</span>
                  <button
                    className="btn btn-sm btn-ghost"
                    title="Bỏ gắn tài khoản Minecraft này"
                    disabled={busy !== null}
                    onClick={() => void run("link", () => api.lunaAccountUnlink(l.uuid), `Đã bỏ gắn ${l.name}`)}
                  >
                    <Unlink size={14} />
                  </button>
                </li>
              ))}
            </ul>
          )}

          {st.currentLinked === false && (
            <button
              className="btn btn-primary"
              disabled={busy !== null}
              onClick={() => void run("link", () => api.lunaAccountLink(), "Đã gắn tài khoản Minecraft đang chọn")}
            >
              <Link2 size={15} /> {busy === "link" ? "Đang xác minh với Mojang…" : "Gắn tài khoản Minecraft đang chọn"}
            </button>
          )}
          {!st.currentIsMicrosoft && (
            <p className="faint">Tài khoản offline không gắn được (không chứng minh được là của bạn) — chọn tài khoản Microsoft để gắn.</p>
          )}
        </div>
      )}
    </section>
  );
}
