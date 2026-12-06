"use client";

import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import { Check, Copy, ImageUp, LogIn, Trash2, UserRound } from "lucide-react";
import { useState } from "react";
import { api, errorText, type Account, type DeviceCode, type SkinModel } from "@/lib/api";
import { useStore } from "@/lib/store";
import { LunaAccountCard } from "./LunaAccountCard";
import { Page } from "./Page";
import { SkinHead } from "./SkinHead";
import s from "./account.module.css";

function ModelPicker({ value, onChange, disabled }: { value: SkinModel; onChange: (m: SkinModel) => void; disabled?: boolean }) {
  return (
    <div className="seg" role="group" aria-label="Kiểu nhân vật">
      <button aria-pressed={value === "classic"} disabled={disabled} onClick={() => onChange("classic")}>
        Nam
      </button>
      <button aria-pressed={value === "slim"} disabled={disabled} onClick={() => onChange("slim")}>
        Nữ
      </button>
    </div>
  );
}

function AccountRow({ acc }: { acc: Account }) {
  const { refreshAccounts, toast } = useStore();
  const [busy, setBusy] = useState(false);

  const run = async (fn: () => Promise<void>, ok?: string) => {
    setBusy(true);
    try {
      await fn();
      await refreshAccounts();
      if (ok) toast("success", ok);
    } catch (e) {
      toast("error", errorText(e));
    } finally {
      setBusy(false);
    }
  };

  const uploadSkin = async () => {
    const file = await openDialog({ filters: [{ name: "Skin PNG", extensions: ["png"] }], multiple: false });
    if (typeof file !== "string") return;
    await run(() => api.uploadSkin(acc.id, file, acc.skinModel), "Đã đổi skin");
  };

  return (
    <div className={s.row} data-selected={acc.selected}>
      <button className={s.rowMain} onClick={() => !acc.selected && run(() => api.selectAccount(acc.id))}>
        <SkinHead account={acc} size={40} />
        <div className="grow">
          <div className={s.name}>{acc.name}</div>
          <div className="row" style={{ gap: 6 }}>
            <span className={acc.kind === "microsoft" ? "chip chip-accent" : "chip"}>
              {acc.kind === "microsoft" ? "Microsoft" : "Offline"}
            </span>
            {acc.selected && (
              <span className="chip chip-success">
                <Check /> Đang dùng
              </span>
            )}
          </div>
        </div>
      </button>
      <ModelPicker
        value={acc.skinModel}
        disabled={busy}
        onChange={(m) => run(() => api.setSkinModel(acc.id, m), m === "slim" ? "Đã chuyển sang dáng nữ" : "Đã chuyển sang dáng nam")}
      />
      {acc.kind === "microsoft" && (
        <button className="btn btn-icon btn-sm" title="Đổi skin" disabled={busy} onClick={uploadSkin}>
          <ImageUp />
        </button>
      )}
      <button className="btn btn-icon btn-sm btn-danger" title="Xoá" disabled={busy} onClick={() => run(() => api.removeAccount(acc.id))}>
        <Trash2 />
      </button>
    </div>
  );
}

function MicrosoftLogin({ onDone }: { onDone: () => void }) {
  const { boot, refreshAccounts, toast } = useStore();
  const [code, setCode] = useState<DeviceCode | null>(null);
  const [busy, setBusy] = useState(false);

  if (!boot.microsoftConfigured) {
    return (
      <p className={s.note}>
        Đăng nhập Microsoft chưa được bật trong bản build này (thiếu Client ID ứng dụng Azure). Xem HANDOFF.md để cấu hình.
      </p>
    );
  }

  const start = async () => {
    setBusy(true);
    try {
      const c = await api.microsoftBegin();
      setCode(c);
      const acc = await api.microsoftFinish();
      await refreshAccounts();
      toast("success", `Đã đăng nhập ${acc.name}`);
      onDone();
    } catch (e) {
      toast("error", errorText(e));
    } finally {
      setBusy(false);
      setCode(null);
    }
  };

  const copy = (text: string, what: string) =>
    navigator.clipboard.writeText(text).then(() => toast("success", `Đã sao chép ${what}`));

  // Giống ATLauncher: nút mở trình duyệt / QR cho điện thoại / link + mã. Link đã điền sẵn mã nên chỉ cần chọn tài khoản.
  if (code) {
    return (
      <div className={s.device}>
        <div className={s.deviceBody}>
          {code.qrSvg && (
            <figure className={s.qr}>
              <img src={`data:image/svg+xml;charset=utf-8,${encodeURIComponent(code.qrSvg)}`} alt="Mã QR đăng nhập Microsoft" />
              <figcaption className="faint">Quét bằng điện thoại</figcaption>
            </figure>
          )}
          <div className={s.deviceSteps}>
            <button className="btn btn-primary" onClick={() => openUrl(code.loginUrl)}>
              <LogIn /> Đăng nhập trên trình duyệt
            </button>
            <p className="muted">Trang Microsoft đã điền sẵn mã, bạn chỉ cần chọn tài khoản và bấm đồng ý.</p>
            <div className={s.linkRow}>
              <span className={s.link}>{code.loginUrl}</span>
              <button className="btn btn-icon btn-sm" title="Sao chép link" onClick={() => copy(code.loginUrl, "link")}>
                <Copy />
              </button>
            </div>
            <p className="faint">
              Mở ở máy khác hoặc bị hỏi mã? Nhập{" "}
              <button className={s.code} title="Sao chép mã" onClick={() => copy(code.userCode, "mã")}>
                {code.userCode} <Copy />
              </button>
            </p>
          </div>
        </div>
        <div className="row" style={{ justifyContent: "center" }}>
          <span className="faint" style={{ display: "flex", alignItems: "center", gap: 8 }}>
            <span className="spinner" /> Đang chờ bạn đăng nhập…
          </span>
          <button className="btn btn-ghost btn-sm" onClick={() => api.microsoftCancel()}>
            Huỷ
          </button>
        </div>
      </div>
    );
  }

  return (
    <button className={`btn btn-primary ${s.msBtn}`} disabled={busy} onClick={start}>
      <svg viewBox="0 0 21 21" aria-hidden>
        <rect x="1" y="1" width="9" height="9" fill="#f25022" />
        <rect x="11" y="1" width="9" height="9" fill="#7fba00" />
        <rect x="1" y="11" width="9" height="9" fill="#00a4ef" />
        <rect x="11" y="11" width="9" height="9" fill="#ffb900" />
      </svg>
      Đăng nhập bằng Microsoft
    </button>
  );
}

function OfflineForm({ onDone }: { onDone: () => void }) {
  const { boot, refreshAccounts, toast } = useStore();
  const [name, setName] = useState("");
  const [model, setModel] = useState<SkinModel>("classic");
  const [busy, setBusy] = useState(false);
  const valid = /^[A-Za-z0-9_]{3,16}$/.test(name);

  if (!boot.offlineAllowed) {
    return <p className={s.note}>Hãy đăng nhập tài khoản Microsoft có bản quyền một lần để mở khoá chế độ offline.</p>;
  }

  const add = async () => {
    setBusy(true);
    try {
      await api.addOfflineAccount(name, model);
      await refreshAccounts();
      toast("success", `Đã thêm ${name}`);
      setName("");
      onDone();
    } catch (e) {
      toast("error", errorText(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className={s.offline}>
      <div className="field">
        <label htmlFor="offline-name">Tên trong game</label>
        <input
          id="offline-name"
          className="input"
          placeholder="VD: Luna_2026"
          maxLength={16}
          value={name}
          onChange={(e) => setName(e.target.value.replace(/\s/g, ""))}
          onKeyDown={(e) => e.key === "Enter" && valid && add()}
        />
        <span className="hint">3–16 ký tự: chữ không dấu, số, dấu gạch dưới.</span>
      </div>
      <div className="field">
        <span className="label">Ngoại hình</span>
        <div className={s.models}>
          {(["classic", "slim"] as const).map((m) => (
            <button key={m} className={s.modelCard} aria-pressed={model === m} onClick={() => setModel(m)}>
              <span className={s.figure} data-model={m}>
                <i />
                <b />
                <em />
                <em />
              </span>
              <strong>{m === "classic" ? "Nam" : "Nữ"}</strong>
              <span className="faint">{m === "classic" ? "Dáng Steve · tay 4px" : "Dáng Alex · tay 3px"}</span>
            </button>
          ))}
        </div>
      </div>
      <button className="btn btn-primary" disabled={!valid || busy} onClick={add}>
        <UserRound /> Thêm tài khoản offline
      </button>
    </div>
  );
}

/** Tab "Tài khoản": danh sách bên trái, khung thêm tài khoản bên phải (bố cục giống tab Accounts của ATLauncher). */
export function AccountsView() {
  const { accounts, setView, instances } = useStore();
  const [tab, setTab] = useState<"microsoft" | "offline">("microsoft");
  // Thêm xong tài khoản đầu tiên thì đưa người chơi về trang chủ (hoặc trang tạo phiên bản nếu chưa có).
  const done = () => accounts.length === 0 && setView(instances.length ? "home" : "create");

  return (
    <Page
      word="PROFILE"
      icon="accounts"
      eyebrow="Hồ sơ của bạn"
      title="Tài khoản"
      sub="Chọn tài khoản dùng để chơi, đổi kiểu nhân vật nam/nữ."
    >
      <LunaAccountCard />
      <div className={s.columns}>
        <section className={`card panel ${s.panel}`}>
          <div className="sec-head">
            <h2 className="section-title">
              Đã thêm <small>/ {String(accounts.length).padStart(2, "0")}</small>
            </h2>
          </div>
          {accounts.length > 0 ? (
            <div className={s.list}>
              {accounts.map((a) => (
                <AccountRow key={a.id} acc={a} />
              ))}
            </div>
          ) : (
            <div className="empty">Chưa có tài khoản nào.</div>
          )}
        </section>
        <section className={`card panel ${s.panel}`}>
          <div className="sec-head">
            <h2 className="section-title">Thêm tài khoản</h2>
            <div className="seg">
              <button aria-pressed={tab === "microsoft"} onClick={() => setTab("microsoft")}>
                Microsoft
              </button>
              <button aria-pressed={tab === "offline"} onClick={() => setTab("offline")}>
                Offline
              </button>
            </div>
          </div>
          {tab === "microsoft" ? <MicrosoftLogin onDone={done} /> : <OfflineForm onDone={done} />}
        </section>
      </div>
    </Page>
  );
}
