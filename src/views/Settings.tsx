"use client";

import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { FolderOpen, RefreshCw } from "lucide-react";
import { useEffect, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { Art } from "@/components/Art";
import { Page } from "@/components/Page";
import { api, errorText, type HorizonStatus } from "@/lib/api";
import type { ArtName } from "@/lib/art";
import { cx } from "@/lib/format";
import { useStore } from "@/lib/store";
import s from "./settings.module.css";

function Row({ title, hint, children }: { title: string; hint?: ReactNode; children: ReactNode }) {
  return (
    <div className={s.row}>
      <div className={s.rowText}>
        <strong>{title}</strong>
        {hint && <span>{hint}</span>}
      </div>
      <div className={s.rowControl}>{children}</div>
    </div>
  );
}

function Switch({ checked, onChange, label }: { checked: boolean; onChange: (v: boolean) => void; label: string }) {
  return <button className="switch" role="switch" aria-checked={checked} aria-label={label} onClick={() => onChange(!checked)} />;
}

function Section({ id, no, icon, title, latin, children }: { id: string; no: string; icon: ArtName; title: string; latin: string; children: ReactNode }) {
  return (
    <section id={id} className={cx("card panel", s.section)}>
      <header className={s.secHead}>
        <Art name={icon} size={40} className={s.secIcon} />
        <div>
          <span className={s.secNo}>
            {no} <i>/</i> {latin}
          </span>
          <h2>{title}</h2>
        </div>
      </header>
      {children}
    </section>
  );
}

const INDEX: { id: string; title: string }[] = [
  { id: "set-game", title: "Game" },
  { id: "set-java", title: "Java" },
  { id: "set-security", title: "Bảo mật" },
  { id: "set-discord", title: "Discord" },
  { id: "set-advanced", title: "Nâng cao" },
  { id: "set-about", title: "Giới thiệu" },
];

export function SettingsView() {
  const { settings, updateSettings, boot, toast, installUpdate, brand } = useStore();
  const [checking, setChecking] = useState(false);
  const [jvm, setJvm] = useState(settings.jvmArgs);
  const [horizon, setHorizon] = useState<HorizonStatus | null>(null);
  const [current, setCurrent] = useState(INDEX[0].id);
  const wrap = useRef<HTMLDivElement>(null);

  useEffect(() => {
    api
      .horizonStatus()
      .then(setHorizon)
      .catch(() => {});
  }, []);

  // Mục lục bên trái sáng theo khối đang xem (theo vị trí cuộn của trang).
  useEffect(() => {
    const page = wrap.current?.closest(".page");
    if (!page) return;
    let frame = 0;
    const on = () => {
      if (frame) return;
      frame = requestAnimationFrame(() => {
        frame = 0;
        const top = page.getBoundingClientRect().top + 120;
        let cur = INDEX[0].id;
        for (const { id } of INDEX) {
          const el = document.getElementById(id);
          if (el && el.getBoundingClientRect().top <= top) cur = id;
        }
        if (page.scrollTop + page.clientHeight >= page.scrollHeight - 4) cur = INDEX[INDEX.length - 1].id;
        setCurrent(cur);
      });
    };
    page.addEventListener("scroll", on, { passive: true });
    return () => {
      cancelAnimationFrame(frame);
      page.removeEventListener("scroll", on);
    };
  }, []);

  const checkUpdate = async () => {
    setChecking(true);
    try {
      const { check } = await import("@tauri-apps/plugin-updater");
      const u = await check();
      if (!u) toast("success", "Bạn đang dùng bản mới nhất.");
      else await installUpdate(u);
    } catch (e) {
      toast("error", `Không kiểm tra được bản cập nhật: ${errorText(e)}`);
    } finally {
      setChecking(false);
    }
  };

  const memPct = `${((settings.memoryMb - 1024) / (16384 - 1024)) * 100}%`;

  return (
    <Page word="SETTINGS" icon="settings" eyebrow="Những điều nhỏ tạo khác biệt" title="Cài đặt" sub="Thay đổi được lưu ngay.">
      <div className={s.layout} ref={wrap}>
        <nav className={s.index} aria-label="Mục cài đặt">
          {INDEX.map(({ id, title }, i) => (
            <button
              key={id}
              aria-current={current === id ? "true" : undefined}
              onClick={() => document.getElementById(id)?.scrollIntoView({ behavior: settings.reduceMotion ? "auto" : "smooth", block: "start" })}
            >
              <i>{String(i + 1).padStart(2, "0")}</i>
              {title}
            </button>
          ))}
        </nav>

        <div className={s.sections}>
          <Section id="set-game" no="01" latin="GAME" icon="game" title="Game">
            <Row
              title={`RAM tối đa: ${(settings.memoryMb / 1024).toFixed(1)} GB`}
              hint="4–6 GB là đủ cho đa số modpack. Cấp quá nhiều có thể làm game giật."
            >
              <input
                className="range"
                type="range"
                min={1024}
                max={16384}
                step={512}
                aria-label="RAM tối đa"
                value={settings.memoryMb}
                onChange={(e) => updateSettings({ memoryMb: Number(e.target.value) })}
                style={{ width: 240, "--p": memPct } as CSSProperties}
              />
            </Row>
            <Row title="Độ phân giải cửa sổ" hint="Để trống = mặc định của game.">
              <div className="row">
                <input
                  className="input"
                  style={{ width: 90 }}
                  placeholder="Rộng"
                  inputMode="numeric"
                  aria-label="Chiều rộng"
                  value={settings.gameWidth ?? ""}
                  onChange={(e) => updateSettings({ gameWidth: Number(e.target.value) || null })}
                />
                <span className="faint">×</span>
                <input
                  className="input"
                  style={{ width: 90 }}
                  placeholder="Cao"
                  inputMode="numeric"
                  aria-label="Chiều cao"
                  value={settings.gameHeight ?? ""}
                  onChange={(e) => updateSettings({ gameHeight: Number(e.target.value) || null })}
                />
              </div>
            </Row>
            <Row title="Ẩn launcher khi đang chơi" hint="Hiện lại khi game tắt.">
              <Switch label="Ẩn launcher khi đang chơi" checked={settings.hideOnLaunch} onChange={(v) => updateSettings({ hideOnLaunch: v })} />
            </Row>
          </Section>

          <Section id="set-java" no="02" latin="JAVA" icon="java" title="Java">
            <Row title="Đường dẫn Java" hint="Để trống: tự tải đúng bản Java của Mojang cho từng phiên bản game.">
              <div className="row">
                <input
                  className="input"
                  style={{ width: 260 }}
                  placeholder="Tự động"
                  aria-label="Đường dẫn Java"
                  value={settings.javaPath ?? ""}
                  onChange={(e) => updateSettings({ javaPath: e.target.value || null })}
                />
                <button
                  className="btn"
                  onClick={async () => {
                    const f = await openDialog({ filters: [{ name: "Java", extensions: ["exe"] }] });
                    if (typeof f === "string") updateSettings({ javaPath: f });
                  }}
                >
                  Chọn…
                </button>
              </div>
            </Row>
            <Row
              title="Tham số JVM"
              hint="Đã tự bật bộ G1 tối ưu RAM (trả RAM thừa cho Windows khi rảnh). Chỉ nhập khi cần; chọn GC khác (vd. -XX:+UseZGC) sẽ thay bộ mặc định."
            >
              <input
                className="input mono"
                style={{ width: 340 }}
                placeholder="Để trống = dùng bộ G1 tối ưu sẵn"
                aria-label="Tham số JVM"
                value={jvm}
                onChange={(e) => setJvm(e.target.value)}
                onBlur={() => jvm !== settings.jvmArgs && updateSettings({ jvmArgs: jvm })}
              />
            </Row>
          </Section>

          <Section id="set-security" no="03" latin="SECURITY" icon="shield" title="Bảo mật">
            <Row title="Quét mod độc hại" hint="Quét khi cài và trước mỗi lần chơi. Mod nguy hiểm bị chặn và chuyển vào thư mục cách ly.">
              <Switch label="Quét mod độc hại" checked={settings.scanMods} onChange={(v) => updateSettings({ scanMods: v })} />
            </Row>
            <Row
              title="Tự tắt mod gây treo / chậm"
              hint="Trước mỗi lần chơi, tắt các mod đã biết làm đứng game (vd. server-unpacker khi vào Wynncraft) hoặc tốn tài nguyên vô ích. Bật lại được ở mục Mod."
            >
              <Switch label="Tự tắt mod gây treo / chậm" checked={settings.modGuard} onChange={(v) => updateSettings({ modGuard: v })} />
            </Row>
          </Section>

          <Section id="set-discord" no="04" latin="DISCORD" icon="discord" title="Discord">
            <Row
              title="Hiện hoạt động trên Discord"
              hint={
                boot.discordReadyBrands.includes(settings.brand)
                  ? "Bạn bè thấy bạn đang ở launcher, đang chơi phiên bản nào, và đang ở server nào cùng thời gian chơi. Cần mở app Discord trên máy."
                  : "Chưa hoạt động: bản launcher này chưa có Discord Application ID (chủ launcher điền vào branding/brands.json rồi build lại)."
              }
            >
              <Switch label="Hiện hoạt động trên Discord" checked={settings.discordPresence} onChange={(v) => updateSettings({ discordPresence: v })} />
            </Row>
          </Section>

          <Section id="set-advanced" no="05" latin="ADVANCED" icon="settings" title="Nâng cao">
            <Row title="Tự động cập nhật" hint="Mở launcher là tự tải và cài bản mới; đang mở thì 15 phút kiểm tra lại một lần.">
              <div className="row">
                <button className="btn btn-sm" disabled={checking} onClick={checkUpdate}>
                  {checking ? <span className="spinner" /> : <RefreshCw />} Kiểm tra ngay
                </button>
                <Switch label="Tự động cập nhật" checked={settings.autoUpdate} onChange={(v) => updateSettings({ autoUpdate: v })} />
              </div>
            </Row>
            <Row title="Thư mục dữ liệu" hint={<span className="mono">{boot.dataDir}</span>}>
              <button className="btn btn-sm" onClick={() => api.openDataFolder()}>
                <FolderOpen /> Mở
              </button>
            </Row>
          </Section>

          <Section id="set-about" no="06" latin="ABOUT" icon="star" title="Giới thiệu">
            <div className={s.about}>
              <span className={s.aboutVer}>
                {brand.name} <b>v{boot.version}</b>
              </span>
              <p>Không liên kết với Mojang hay Microsoft. Minecraft là thương hiệu của Mojang AB.</p>
              <div className={s.horizon}>
                <span className="eyebrow">Horizon · thử nghiệm</span>
                <p>
                  Horizon là Minecraft {horizon?.minecraft ?? "26.3"} viết lại bằng Rust, chọn được ở Tạo phiên bản. Cần tài khoản Microsoft có bản
                  quyền Minecraft Java.
                  {horizon?.installed && horizon.version ? ` Bản build đang cài: ${horizon.version}.` : ""}
                </p>
                {horizon?.notice && <p className={s.notice}>{horizon.notice}</p>}
              </div>
            </div>
          </Section>
        </div>
      </div>
    </Page>
  );
}
