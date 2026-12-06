"use client";

import { openUrl } from "@tauri-apps/plugin-opener";
import { useMemo } from "react";
import { api, type Instance } from "@/lib/api";
import { Art } from "@/components/Art";
import { moonUrl, splitBrand } from "@/components/BrandLogo";
import { Glyph } from "@/components/Glyph";
import { InstancePicker } from "@/components/InstancePicker";
import { Marquee } from "@/components/Marquee";
import { Page } from "@/components/Page";
import { PlayButton } from "@/components/PlayButton";
import { ServerCard } from "@/components/ServerCard";
import { SkinHead } from "@/components/SkinHead";
import { AURORA, BACKGROUNDS, backgroundUrl, heroLabel, heroUrl, type ArtName } from "@/lib/art";
import { cx, loaderLabel, playTime } from "@/lib/format";
import { useStore } from "@/lib/store";
import s from "./home.module.css";

const pad2 = (n: number) => String(n).padStart(2, "0");
const ramGb = (mb: number) => `${(mb / 1024).toFixed(mb % 1024 ? 1 : 0)} GB`;

/**
 * Trang chủ (bố cục Synth 80 + ngôn ngữ miHoYo): đầu trang, hero lớn (nền theo chế độ, chữ Latin lớn, nút CHƠI 2 tầng
 * + chọn phiên bản), dãy phiên bản đã cài, máy chủ, dải lối tắt, dải chữ chạy, tin tức.
 */
export function Home() {
  const {
    brand,
    account,
    boot,
    instances,
    selected,
    selectInstance,
    setView,
    settings,
    news,
    availableUpdate,
    installUpdate,
    launches,
    mode,
  } = useStore();
  const aurora = (k: keyof typeof AURORA) => AURORA[k];
  const heroSrc = heroUrl(mode, settings.heroArt);
  const heroName = heroLabel(mode, settings.heroArt);
  const postImg = (i: number) => backgroundUrl(BACKGROUNDS[(i + 3) % BACKGROUNDS.length].id);
  // Ghi chú phát hành + tin thường, mới nhất trước (ngày bằng nhau thì bản cập nhật đứng trước).
  const posts = useMemo(() => {
    const releases = (news?.releases ?? []).map((r) => ({ release: r, news: null, date: r.date }));
    const others = (news?.announcements ?? boot.news).map((n) => ({ release: null, news: n, date: n.date }));
    return [...releases, ...others].sort((a, b) => b.date.localeCompare(a.date)).slice(0, 6);
  }, [news, boot.news]);
  // Dãy phiên bản: đang chọn trước, còn lại theo lần chơi gần nhất (tối đa 4).
  const shelf = useMemo(() => {
    const rest = instances
      .filter((i) => i.id !== selected?.id)
      .sort((a, b) => (b.lastPlayed ?? b.createdAt).localeCompare(a.lastPlayed ?? a.createdAt));
    return (selected ? [selected, ...rest] : rest).slice(0, 4);
  }, [instances, selected]);
  const featured = boot.servers.filter((x) => x.featured);
  const servers = featured.length ? featured : boot.servers.slice(0, 3);
  const running = selected ? launches[selected.id]?.phase === "running" : false;
  const [w1, w2] = splitBrand(brand.name);

  const shortcuts: [ArtName, string, string, () => void][] = [
    ["mods", "Mod", "MODS", () => setView("mods")],
    ["resourcepacks", "Resource pack", "PACKS", () => setView("resourcepacks")],
    ["shaders", "Shader", "SHADERS", () => setView("shaders")],
    ["folder", "Thư mục game", "FOLDER", () => void (selected ? api.openInstanceFolder(selected.id) : api.openDataFolder())],
  ];
  const strip = {
    simple: { tag: "QUICK ACCESS", title: "Lối tắt của bạn" },
    synth80: { tag: "THE CRYSTAL COLLECTION", title: "Bộ sưu tập pha lê" },
    cute: { tag: "SWEET CORNER", title: "Góc nhỏ của bạn" },
  }[mode];

  return (
    <Page
      word="PLAY"
      eyebrow={account ? `Chào mừng trở lại, ${account.name}` : "Chào mừng bạn"}
      title="Một thế giới đang chờ bạn."
      sub="Chọn phiên bản, vào máy chủ và bắt đầu hành trình."
      actions={
        account ? (
          <button className={s.who} onClick={() => setView("accounts")} title="Tài khoản">
            <SkinHead account={account} size={28} />
            <span>
              <b className="truncate">{account.name}</b>
              <small>{account.kind === "microsoft" ? "Microsoft" : "Offline"} · hồ sơ sẵn sàng</small>
            </span>
            <Glyph name="chevron_right" />
          </button>
        ) : (
          <button className="btn btn-primary" onClick={() => setView("accounts")}>
            <Glyph name="profile" /> Thêm tài khoản
          </button>
        )
      }
    >
      <section className={s.hero}>
        <div className={s.heroFrame} aria-hidden>
          <img className={s.heroBg} src={heroSrc} alt="" draggable={false} />
          <span className={s.heroVeil} />
          <span className={s.heroScan} data-deco />
        </div>
        <span className={cx("cross", s.cx1)} aria-hidden />
        <span className={cx("cross", s.cx2)} aria-hidden />
        <span className={s.heroTag}>
          {w1} <i>/</i> V{boot.version}
        </span>
        <div className={s.heroCopy}>
          <span className="eyebrow">{selected ? `${selected.name} / phiên bản đang chọn` : "Bắt đầu hành trình"}</span>
          <h2 className={s.display}>
            <span>{w1}</span>
            {w2 && <span className={s.displayGrad}>{w2}.</span>}
          </h2>
          {selected ? (
            <p className={s.meta}>
              Minecraft {selected.gameVersion} <i>/</i> {loaderLabel[selected.loader] ?? selected.loader}
              {selected.fo ? (
                <>
                  {" "}
                  <i>/</i> Fabulously Optimized {selected.fo.versionNumber}
                </>
              ) : null}{" "}
              <i>/</i> {playTime(selected.playTimeSecs)}
            </p>
          ) : (
            <p className={s.meta}>Tạo phiên bản đầu tiên để bắt đầu.</p>
          )}
          <div className={s.heroPlay}>
            <PlayButton instance={selected} />
            {instances.length > 0 && <InstancePicker />}
          </div>
        </div>
        {(mode === "simple" || mode === "synth80") && (
          <div className={s.emblem} aria-hidden>
            <span className={s.orbit} data-deco />
            <img src={moonUrl(settings.moon, mode)} alt="" draggable={false} />
            <small>CRYSTAL FREQUENCY</small>
          </div>
        )}
        {mode === "cute" && <img className={s.mascot} src={running ? AURORA.gaming : AURORA.wave} alt="" draggable={false} />}
        <button className={s.heroNote} onClick={() => setView("appearance")}>
          <Glyph name="image" /> {heroName} · đổi nền
        </button>
      </section>

      <section>
        <div className="sec-head">
          <h2 className="section-title">
            Đã cài đặt <small>/ {pad2(instances.length)}</small>
          </h2>
          <button className="link" onClick={() => setView(instances.length ? "instances" : "create")}>
            {instances.length > shelf.length ? "Xem tất cả" : "Quản lý"} <Glyph name="chevron_right" />
          </button>
        </div>
        {shelf.length ? (
          <div className={s.shelf}>
            {shelf.map((i) => (
              <InstanceTile key={i.id} inst={i} active={i.id === selected?.id} thumb={heroSrc} />
            ))}
            {shelf.length % 2 === 1 && (
              <button className={cx("card hov", s.tile, s.addTile)} onClick={() => setView("create")}>
                <Art name="create" size={44} />
                <span>
                  <b>Tạo phiên bản mới</b>
                  <small>Fabric, NeoForge, Quilt… hoặc gói tối ưu sẵn.</small>
                </span>
              </button>
            )}
          </div>
        ) : (
          <div className={cx("card", s.emptyTile)}>
            <img src={aurora("curious")} alt="" />
            <div className="grow">
              <strong>Chưa có phiên bản nào</strong>
              <small>Tạo một phiên bản để bắt đầu chơi — file game chỉ tải khi bấm Chơi lần đầu.</small>
            </div>
            <button className="btn btn-primary" onClick={() => setView("create")}>
              <Glyph name="plus" /> Tạo phiên bản
            </button>
          </div>
        )}
      </section>

      <section>
        <div className="sec-head">
          <h2 className="section-title">
            Máy chủ <small>/ {pad2(boot.servers.length)}</small>
          </h2>
          <button className="link" onClick={() => setView("servers")}>
            Xem tất cả <Glyph name="chevron_right" />
          </button>
        </div>
        <div className="stack">
          {servers.map((sv) => (
            <ServerCard key={sv.address} server={sv} />
          ))}
          {servers.length === 0 && <div className="card empty">Bản build này chưa có server cài sẵn.</div>}
        </div>
      </section>

      <section className={cx("card", s.strip)}>
        <div className={s.stripText}>
          <span className={s.stripTag}>{strip.tag}</span>
          <strong>{strip.title}</strong>
          <small>Mod · Resource pack · Shader · Thư mục game</small>
        </div>
        <div className={s.stripItems}>
          {shortcuts.map(([ic, label, latin, go]) => (
            <button key={label} className={s.shortcut} onClick={go}>
              <Art name={ic} size={56} />
              <span>{label}</span>
              <i>{latin}</i>
            </button>
          ))}
        </div>
      </section>

      <Marquee items={[brand.name, "Sinh tồn", "Phiêu lưu", "Sáng tạo", "Máy chủ", "Pha lê", "Bạn bè", "Khám phá"]} />

      <section>
        <div className="sec-head">
          <h2 className="section-title">
            Tin tức & cập nhật <small>/ NEWS</small>
          </h2>
        </div>
        <div className={s.news}>
          {availableUpdate && (
            <article className={cx("card", s.post, s.updatePost)}>
              <img src={aurora("success")} alt="" className={s.postArt} />
              <div className={s.postText}>
                <span className="eyebrow">Bản mới</span>
                <h3>
                  {brand.name} {availableUpdate.version} đã sẵn sàng
                </h3>
                {availableUpdate.notes && <p className={s.notesText}>{availableUpdate.notes}</p>}
                <button className="btn btn-primary btn-sm" onClick={() => void installUpdate(availableUpdate.update)}>
                  <Glyph name="download" /> Cập nhật ngay
                </button>
              </div>
            </article>
          )}
          {posts.map(({ release: r, news: n }, i) => (
            <article key={r ? `v-${r.version}` : `${n?.date}-${n?.title}`} className={cx("card hov", s.post)}>
              <div className={s.postImg}>
                <img src={postImg(i)} alt="" loading="lazy" draggable={false} />
                <span className={s.postNo}>{pad2(i + 1)}</span>
              </div>
              <div className={s.postText}>
                <span className={s.postMeta}>
                  {r ? `Cập nhật ${r.version}` : "Tin tức"} · {new Date((r ?? n)!.date).toLocaleDateString("vi-VN")}
                  {r && r.version === boot.version ? <em>Bạn đang dùng</em> : null}
                </span>
                <h3>{r ? r.title : n!.title}</h3>
                {r ? (
                  <ul className={s.notes}>
                    {r.items.slice(0, 3).map((it) => (
                      <li key={it}>{it}</li>
                    ))}
                  </ul>
                ) : (
                  <p>{n!.body}</p>
                )}
                {n?.link && (
                  <button className="link" onClick={() => openUrl(n.link!)}>
                    Xem thêm <Glyph name="chevron_right" />
                  </button>
                )}
              </div>
            </article>
          ))}
          {posts.length === 0 && !availableUpdate && <div className="card empty">Chưa có tin tức.</div>}
        </div>
      </section>
    </Page>
  );
}

/** Thẻ phiên bản trong dãy "Đã cài đặt" (ảnh thu nhỏ + tên + thông tin + 2 nút). */
function InstanceTile({ inst, active, thumb }: { inst: Instance; active: boolean; thumb: string }) {
  const { boot, settings, selectInstance, setView, launches, brand } = useStore();
  const running = launches[inst.id]?.phase === "running";
  const ingame = inst.loader === "fabric" && boot.ingameVersions.includes(inst.gameVersion);
  const art: ArtName = inst.fo ? "fps" : inst.loader === "vanilla" ? "vanilla" : "modded";
  return (
    <article className={cx("card hov", s.tile)} data-active={active}>
      <div className={s.thumb}>
        <img className={s.thumbBg} src={thumb} alt="" draggable={false} />
        <Art name={art} size={54} className={s.thumbArt} />
      </div>
      <div className={s.tileBody}>
        <div className={s.tileHead}>
          <strong className="truncate">{inst.name}</strong>
          {running ? (
            <span className="chip chip-success">Đang chơi</span>
          ) : active ? (
            <span className="chip chip-accent">Đang chọn</span>
          ) : null}
        </div>
        <span className={s.tileMeta}>
          {inst.gameVersion} · {loaderLabel[inst.loader] ?? inst.loader} · {ramGb(inst.memoryMb ?? settings.memoryMb)} RAM ·{" "}
          {playTime(inst.playTimeSecs)}
        </span>
        {active && ingame && <span className={s.tileNote}>☾ Có giao diện {brand.name} trong game</span>}
        <div className={s.tileActions}>
          {active ? (
            <>
              <PlayButton instance={inst} compact />
              {inst.loader !== "vanilla" && (
                <button className="btn btn-sm" onClick={() => setView("mods")}>
                  <Glyph name="mods" /> Mod & tài nguyên
                </button>
              )}
            </>
          ) : (
            <>
              <button className="btn btn-sm" onClick={() => void selectInstance(inst.id)}>
                <Glyph name="check" /> Chọn phiên bản
              </button>
              <button
                className="btn btn-sm btn-ghost"
                onClick={() => {
                  void selectInstance(inst.id);
                  setView("instances");
                }}
              >
                <Glyph name="settings" /> Tuỳ chỉnh
              </button>
            </>
          )}
        </div>
      </div>
    </article>
  );
}
