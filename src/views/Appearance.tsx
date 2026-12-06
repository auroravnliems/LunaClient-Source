"use client";

import type { ReactNode } from "react";
import { moonUrl } from "@/components/BrandLogo";
import { Glyph } from "@/components/Glyph";
import { Page } from "@/components/Page";
import type { Settings, UiMode } from "@/lib/api";
import { BACKGROUNDS, DEFAULT_BACKGROUND, SYNTH_HERO_ID, SYNTH_HORIZON, backgroundUrl } from "@/lib/art";
import { cx } from "@/lib/format";
import { useStore } from "@/lib/store";
import s from "./appearance.module.css";

function Setting({ title, hint, children }: { title: string; hint: ReactNode; children: ReactNode }) {
  return (
    <div className={s.setting}>
      <div className={s.settingText}>
        <b>{title}</b>
        <p>{hint}</p>
      </div>
      <div className={s.settingControl}>{children}</div>
    </div>
  );
}

const MODES: { id: UiMode; name: string; latin: string; desc: string }[] = [
  { id: "simple", name: "Simple", latin: "SIMPLE", desc: "Gọn gàng kiểu ShunguangDecor: xanh trời, cyan, hồng nhạt, icon nét." },
  { id: "synth80", name: "Synth 80", latin: "SYNTH 80", desc: "Synth 80 Crystal: neon magenta – cyan, pha lê amethyst, chân trời." },
  { id: "cute", name: "Cute", latin: "PASTEL", desc: "Hồng và xanh của bộ asset, Aurora chibi khắp nơi." },
];

const MOONS: [Settings["moon"], string][] = [
  ["", "Theo chế độ"],
  ["synth", "Synth 80"],
  ["crystal", "Pha lê"],
  ["cute_pink_cyan", "Hồng & xanh"],
];

/** Tab "Giao diện": tên client, chế độ, logo, chuyển động là các lựa chọn độc lập + nền trang chủ. */
export function Appearance() {
  const { settings, updateSettings, boot, mode } = useStore();
  const shade = settings.themeShade === "light" ? "light" : "dark";
  const modes = MODES;

  const pickMode = (id: UiMode) => void updateSettings({ uiMode: id });

  // Nền trang chủ: ô đầu = "theo chế độ" (Simple: chân trời Synth, Cute: Cổng trăng), rồi các nền còn lại.
  const gallery: { id: string; label: string; src: string; auto?: boolean }[] = [
    {
      id: DEFAULT_BACKGROUND,
      label: mode === "synth80" ? "Chân trời Synth 80" : "Cổng trăng",
      src: mode === "synth80" ? SYNTH_HORIZON : backgroundUrl(DEFAULT_BACKGROUND),
      auto: true,
    },
    ...(mode === "synth80" ? [] : [{ id: SYNTH_HERO_ID, label: "Chân trời Synth 80", src: SYNTH_HORIZON }]),
    ...BACKGROUNDS.filter((b) => b.id !== DEFAULT_BACKGROUND).map((b) => ({ ...b, src: backgroundUrl(b.id) })),
  ];

  return (
    <Page
      word="STYLE"
      icon="appearance"
      eyebrow="Thiết kế theo cách của bạn"
      title="Giao diện"
      sub="Tên client, chế độ, logo và nền trang chủ là các lựa chọn độc lập, đổi lúc nào cũng được."
    >
      <div className={s.shadeRow}>
        <div className="sec-head" style={{ margin: 0, flex: 1 }}>
          <h2 className="section-title">
            Chủ đề <small>/ {String(modes.length).padStart(2, "0")}</small>
          </h2>
        </div>
        <div className="seg" role="radiogroup" aria-label="Nền sáng hoặc tối">
          <button role="radio" aria-pressed={shade === "light"} aria-checked={shade === "light"} onClick={() => updateSettings({ themeShade: "light" })}>
            <Glyph name="sun" /> Sáng
          </button>
          <button role="radio" aria-pressed={shade === "dark"} aria-checked={shade === "dark"} onClick={() => updateSettings({ themeShade: "dark" })}>
            <Glyph name="moon" /> Tối
          </button>
        </div>
      </div>
      <section className={s.modes} role="radiogroup" aria-label="Chủ đề giao diện" data-shade={shade}>
        {modes.map((m) => (
          <button
            key={m.id}
            role="radio"
            className={s.mode}
            data-mode={m.id}
            aria-checked={mode === m.id}
            onClick={() => pickMode(m.id)}
          >
            <span className={s.preview} aria-hidden>
              <span className={s.pvTitle} />
              <span className={s.pvHero}>
                <i />
                <i />
              </span>
              <span className={s.pvCards}>
                <i />
                <i />
              </span>
              <span className={s.pvRail}>
                <i />
                <i />
                <i />
                <i />
              </span>
            </span>
            <span className={s.modeText}>
              <i>{m.latin}</i>
              <strong>{m.name}</strong>
              <small>
                {m.desc}
              </small>
            </span>
            <span className={s.modeCheck} aria-hidden>
              <Glyph name="check" />
            </span>
          </button>
        ))}
      </section>

      <section className={cx("card panel", s.card)}>
        <div className="sec-head">
          <h2 className="section-title">Diện mạo</h2>
        </div>
        <Setting title="Tên client" hint="Đổi tên và màu thương hiệu hiển thị, không đổi tính năng hay dữ liệu.">
          <div className="seg" role="group" aria-label="Tên client">
            {boot.brands.map((b) => (
              <button key={b.id} aria-pressed={settings.brand === b.id} onClick={() => updateSettings({ brand: b.id })}>
                {b.name}
              </button>
            ))}
          </div>
        </Setting>
        <Setting title="Logo mặt trăng" hint="Dùng được với cả hai tên client; áp dụng cho launcher.">
          <div className={s.moons} role="radiogroup" aria-label="Logo mặt trăng">
            {MOONS.map(([id, label]) => (
              <button key={id || "auto"} role="radio" aria-checked={settings.moon === id} className={s.moon} onClick={() => updateSettings({ moon: id })}>
                <img src={moonUrl(id, mode)} alt="" />
                <small>{label}</small>
              </button>
            ))}
          </div>
        </Setting>
        <Setting
          title="Giảm chuyển động"
          hint="Tắt hiệu ứng trượt, quét và chuyển cảnh của launcher. Chỉ theo lựa chọn này (không theo thiết lập hiệu ứng của Windows)."
        >
          <button
            className="switch"
            role="switch"
            aria-checked={settings.reduceMotion}
            aria-label="Giảm chuyển động"
            onClick={() => updateSettings({ reduceMotion: !settings.reduceMotion })}
          />
        </Setting>
        <Setting
          title="Giao diện nhẹ (máy yếu)"
          hint="Bỏ lưới chạy, vệt sáng, chữ chạy, bóng đổ và mọi animation trang trí; giữ nguyên bố cục và màu. Dùng khi launcher bị giật hoặc máy chạy game đã nặng."
        >
          <button
            className="switch"
            role="switch"
            aria-checked={settings.uiLite}
            aria-label="Giao diện nhẹ"
            onClick={() => updateSettings({ uiLite: !settings.uiLite, uiLiteOffered: true })}
          />
        </Setting>
      </section>

      <section className={cx("card panel", s.card)}>
        <div className="sec-head">
          <h2 className="section-title">
            Nền trang chủ <small>/ {gallery.length}</small>
          </h2>
          <span className="faint">bấm để dùng</span>
        </div>
        <div className={s.gallery} role="radiogroup" aria-label="Nền trang chủ">
          {gallery.map((b) => (
            <button
              key={b.id}
              role="radio"
              aria-checked={settings.heroArt === b.id}
              className={s.bg}
              onClick={() => updateSettings({ heroArt: b.id })}
            >
              <img src={b.src} alt="" loading="lazy" />
              <span>
                {b.label}
                {b.auto && <em>Theo chế độ</em>}
              </span>
            </button>
          ))}
        </div>
      </section>
    </Page>
  );
}
