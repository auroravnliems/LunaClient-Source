"use client";

import { useEffect, useRef, useState } from "react";
import { api, errorText, type UiMode } from "@/lib/api";
import { cx, stageLabel } from "@/lib/format";
import { useStore } from "@/lib/store";
import { Art } from "./Art";
import { Glyph } from "./Glyph";
import { SkinHead } from "./SkinHead";
import s from "./layout.module.css";

/** Thanh dưới (bố cục ATLauncher / Synth 80): công cụ nhanh bên trái, trạng thái + tài khoản bên phải. */
export function BottomBar() {
  const {
    instances,
    launches,
    selected,
    consoleFor,
    setConsoleFor,
    refreshInstances,
    refreshAccounts,
    toast,
    updateSettings,
    mode,
    boot,
  } = useStore();
  const [refreshing, setRefreshing] = useState(false);

  const running = instances.find((i) => launches[i.id]?.phase === "running");
  const preparing = instances.find((i) => launches[i.id]?.phase === "preparing");
  const prep = preparing ? launches[preparing.id] : null;
  const pct = prep?.total ? Math.round(((prep.done ?? 0) / prep.total) * 100) : null;

  // Đổi nhanh: Simple → Synth 80 → Cute → Simple.
  const next: UiMode = mode === "simple" ? "synth80" : mode === "synth80" ? "cute" : "simple";
  const nextName = { simple: "Simple", synth80: "Synth 80", cute: "Cute" }[next];
  const switchMode = () => void updateSettings({ uiMode: next });

  const refresh = async () => {
    setRefreshing(true);
    try {
      await Promise.all([refreshInstances(), refreshAccounts()]);
      toast("success", "Đã làm mới dữ liệu");
    } catch (e) {
      toast("error", errorText(e));
    } finally {
      setRefreshing(false);
    }
  };

  return (
    <footer className={s.bar}>
      <button
        className={cx(s.tool, consoleFor && s.toolOn)}
        disabled={!selected && !running}
        onClick={() => setConsoleFor(consoleFor ? null : (running?.id ?? selected?.id ?? null))}
      >
        <Art name="console" size={18} /> Console
      </button>
      <button className={s.tool} onClick={() => (selected ? api.openInstanceFolder(selected.id) : api.openDataFolder())}>
        <Art name="folder" size={18} /> Mở thư mục
      </button>
      <button className={s.tool} disabled={refreshing} onClick={refresh}>
        <Art name="refresh" size={18} className={refreshing ? s.spinning : undefined} /> Làm mới
      </button>
      <button className={s.tool} onClick={switchMode} title={`Chuyển giao diện sang ${nextName}`}>
        <Art name="theme" size={18} /> {nextName}
      </button>
      <div className="grow" />
      <span className={s.status} data-state={running ? "run" : preparing ? "prep" : "idle"} title={prep?.detail ?? undefined}>
        <span className={s.liveDot} />
        {running ? (
          <>
            Đang chơi <b className="truncate">{running.name}</b>
          </>
        ) : preparing ? (
          <>
            {stageLabel[prep?.stage ?? ""] ?? "Đang chuẩn bị"}
            {pct !== null && prep?.total && prep.total > 1 ? ` · ${pct}%` : "…"}
          </>
        ) : (
          <>Sẵn sàng</>
        )}
      </span>
      <span className={s.ver}>v{boot.version}</span>
      <AccountSwitch />
    </footer>
  );
}

/** Tài khoản đang dùng; bấm để đổi nhanh (menu mở lên trên). */
function AccountSwitch() {
  const { account, accounts, refreshAccounts, setView, toast } = useStore();
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const close = (e: MouseEvent) => !ref.current?.contains(e.target as Node) && setOpen(false);
    const esc = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    document.addEventListener("mousedown", close);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("mousedown", close);
      document.removeEventListener("keydown", esc);
    };
  }, [open]);

  const pick = async (id: string) => {
    setOpen(false);
    try {
      await api.selectAccount(id);
      await refreshAccounts();
    } catch (e) {
      toast("error", errorText(e));
    }
  };

  return (
    <div className={s.accountWrap} ref={ref}>
      <button
        className={s.account}
        onClick={() => (accounts.length ? setOpen((o) => !o) : setView("accounts"))}
        aria-expanded={open}
        aria-haspopup="listbox"
      >
        <SkinHead account={account} size={24} />
        <span className={s.accountText}>
          <b className="truncate">{account?.name ?? "Chưa có tài khoản"}</b>
          <small>{account ? (account.kind === "microsoft" ? "Microsoft" : "Offline") : "Bấm để thêm"}</small>
        </span>
        <Glyph name="chevron_down" className={s.chev} />
      </button>
      {open && (
        <div className={s.accountMenu} role="listbox" aria-label="Đổi tài khoản">
          <span className={s.menuLabel}>Đổi tài khoản</span>
          {accounts.map((a) => (
            <button key={a.id} role="option" aria-selected={a.selected} className={s.accountItem} onClick={() => pick(a.id)}>
              <SkinHead account={a} size={24} />
              <span className="grow truncate">{a.name}</span>
              <small>{a.kind === "microsoft" ? "Microsoft" : "Offline"}</small>
              {a.selected && <Glyph name="check" className={s.check} />}
            </button>
          ))}
          <button
            className={cx(s.accountItem, s.manage)}
            onClick={() => {
              setOpen(false);
              setView("accounts");
            }}
          >
            <Glyph name="profile" /> Quản lý tài khoản
          </button>
        </div>
      )}
    </div>
  );
}
