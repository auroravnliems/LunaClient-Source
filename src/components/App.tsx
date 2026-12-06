"use client";

import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, type CSSProperties } from "react";
import { inTauri } from "@/lib/api";
import { SYNTH_HORIZON } from "@/lib/art";
import { StoreProvider, useStore } from "@/lib/store";
import { AccountsView } from "./Accounts";
import { ConsoleDrawer } from "./ConsoleDrawer";
import { BottomBar } from "./BottomBar";
import { Header } from "./Header";
import { ImportOffer } from "./ImportModal";
import { Modal } from "./Modal";
import { Sidebar } from "./Sidebar";
import { Toasts } from "./Toasts";
import { Appearance } from "@/views/Appearance";
import { Wardrobe } from "@/views/Wardrobe";
import { Content } from "@/views/Content";
import { CreateInstance } from "@/views/CreateInstance";
import { Home } from "@/views/Home";
import { Instances } from "@/views/Instances";
import { Servers } from "@/views/Servers";
import { SettingsView } from "@/views/Settings";
import l from "./layout.module.css";
import s from "./shell.module.css";

function Splash({ error }: { error: string | null }) {
  return (
    <div className={s.splash}>
      <div className={s.splashLogo} />
      <span className={s.splashWord}>LOADING</span>
      {error ? (
        <p className={s.splashError}>Không khởi động được launcher: {error}</p>
      ) : (
        <div className={s.splashBar}>
          <span />
        </div>
      )}
    </div>
  );
}

/** Che toàn bộ launcher khi đang tự cập nhật (cài xong launcher tự mở lại). */
function UpdateScreen() {
  const { updating, brand } = useStore();
  if (!updating) return null;
  const pct = updating.total > 0 ? Math.min(100, Math.round((updating.done / updating.total) * 100)) : null;
  return (
    <div className={s.updateScreen} role="alertdialog" aria-live="polite">
      <div className={s.splashLogo} />
      <span className={s.splashWord}>UPDATE</span>
      <p className={s.updateText}>
        {updating.installing
          ? `Đang cài ${brand.name} ${updating.version}… launcher sẽ tự mở lại.`
          : `Đang tải ${brand.name} ${updating.version}${pct === null ? "…" : ` — ${pct}%`}`}
      </p>
      <div className={s.splashBar}>
        {pct === null || updating.installing ? <span /> : <span className={s.barFill} style={{ "--p": pct / 100 } as CSSProperties} />}
      </div>
    </div>
  );
}

/** Lần đầu mở sau khi cập nhật: bản mới có gì. */
function WhatsNew() {
  const { whatsNew, closeWhatsNew, brand } = useStore();
  if (!whatsNew) return null;
  return (
    <Modal
      eyebrow={`Bản cập nhật ${whatsNew.version}`}
      title={`${brand.name} ${whatsNew.version} có gì mới`}
      onClose={closeWhatsNew}
      footer={
        <button className="btn btn-primary" onClick={closeWhatsNew}>
          Đã hiểu
        </button>
      }
    >
      <p className={s.notesTitle}>{whatsNew.title}</p>
      <ul className={s.notes}>
        {whatsNew.items.map((i) => (
          <li key={i}>{i}</li>
        ))}
      </ul>
    </Modal>
  );
}

/** Nền trang trí sau toàn app (mỗi chế độ một kiểu, layout.module.css .backdrop). */
function Backdrop() {
  const { mode } = useStore();
  return (
    <div className={l.backdrop} aria-hidden>
      {mode === "synth80" && (
        <>
          <img className={l.horizon} src={SYNTH_HORIZON} alt="" draggable={false} />
          <div className={l.grid} data-deco />
        </>
      )}
    </div>
  );
}

/**
 * Bố cục Synth 80 (bộ LunaClient-Synth80-V2, cũng là bố cục ATLauncher người dùng chọn 20/10):
 * thanh tiêu đề trên, nội dung trái, cột điều hướng phải, thanh công cụ + tài khoản dưới.
 */
function Shell() {
  const { view } = useStore();
  return (
    <div className={l.app}>
      <Backdrop />
      <Header />
      <main className={l.main}>
        {view === "home" && <Home />}
        {view === "create" && <CreateInstance />}
        {view === "instances" && <Instances />}
        {view === "mods" && <Content kind="mod" key="mod" />}
        {view === "resourcepacks" && <Content kind="resourcepack" key="resourcepack" />}
        {view === "shaders" && <Content kind="shader" key="shader" />}
        {view === "servers" && <Servers />}
        {view === "appearance" && <Appearance />}
        {view === "wardrobe" && <Wardrobe />}
        {view === "accounts" && <AccountsView />}
        {view === "settings" && <SettingsView />}
        <ConsoleDrawer />
      </main>
      <Sidebar />
      <BottomBar />
      <Toasts />
      <WhatsNew />
      <ImportOffer />
      <UpdateScreen />
    </div>
  );
}

/** Cỡ chuẩn của giao diện (bản vẽ Luna UI Studio cũng ở cỡ này). */
const BASE_W = 1200;
const BASE_H = 740;

/**
 * Giao diện phóng theo cỡ cửa sổ: zoom của webview = min(rộng/1200, cao/740) (0,8–2) → cửa sổ nhỏ hay toàn màn hình
 * đều thấy đúng bố cục 1200×740 (chữ vẫn nét vì webview vẽ lại ở tỉ lệ mới, không phải phóng ảnh).
 */
function useUiZoom() {
  useEffect(() => {
    if (!inTauri) return;
    const win = getCurrentWindow();
    const view = getCurrentWebview();
    let last = 0;
    let alive = true;
    const apply = async () => {
      const [size, dpi] = await Promise.all([win.innerSize(), win.scaleFactor()]);
      const k = Math.min(2, Math.max(0.8, Math.min(size.width / dpi / BASE_W, size.height / dpi / BASE_H)));
      const z = Math.round(k * 100) / 100;
      if (alive && z !== last) {
        last = z;
        await view.setZoom(z);
      }
    };
    void apply().catch(() => {});
    const unlisten = win.onResized(() => void apply().catch(() => {}));
    return () => {
      alive = false;
      void unlisten.then((f) => f());
    };
  }, []);
}

export default function App() {
  useUiZoom();
  // Tắt menu chuột phải mặc định của trình duyệt (trừ ô nhập liệu) để giống ứng dụng thật.
  useEffect(() => {
    const block = (e: MouseEvent) => {
      const t = e.target as HTMLElement;
      if (!t.closest("input, textarea, .mono")) e.preventDefault();
    };
    document.addEventListener("contextmenu", block);
    return () => document.removeEventListener("contextmenu", block);
  }, []);

  return (
    <StoreProvider fallback={(err) => <Splash error={err} />}>
      <Shell />
    </StoreProvider>
  );
}
