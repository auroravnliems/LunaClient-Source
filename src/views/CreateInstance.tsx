"use client";

import { useEffect, useMemo, useState } from "react";
import { Art } from "@/components/Art";
import { Glyph } from "@/components/Glyph";
import { LoaderIcon } from "@/components/LoaderIcon";
import { Page } from "@/components/Page";
import { api, errorText, type FoRelease, type GameVersion, type HorizonStatus, type Loader, type LoaderVersion } from "@/lib/api";
import { cx, loaderLabel } from "@/lib/format";
import { useStore } from "@/lib/store";
import s from "./create.module.css";

const LOADERS: Loader[] = ["vanilla", "fabric", "quilt", "forge", "neoforge", "horizon"];

/** Mô tả ngắn từng loader (ô chọn). */
const LOADER_INFO: Record<string, { desc: string }> = {
  vanilla: { desc: "Minecraft nguyên bản" },
  fabric: { desc: "Nhẹ, mod tối ưu" },
  quilt: { desc: "Nhánh của Fabric" },
  forge: { desc: "Modpack lâu đời" },
  neoforge: { desc: "Forge thế hệ mới" },
  horizon: { desc: "Rust · thử nghiệm" },
};

/**
 * Tab "Tạo phiên bản" — theo tab Create Pack của ATLauncher, khoác ngôn ngữ miHoYo: bước 01 chọn bản Minecraft (bảng),
 * bước 02 chọn loader (ô vát góc) + gói cài sẵn + nút tạo. Horizon: ẩn bảng phiên bản (cố định bản của bản build).
 */
export function CreateInstance() {
  const { refreshInstances, toast, setView, selectInstance, boot } = useStore();
  const [showSnapshots, setShowSnapshots] = useState(false);
  const [versions, setVersions] = useState<GameVersion[] | null>(null);
  const [filter, setFilter] = useState("");
  const [game, setGame] = useState("");
  const [loader, setLoader] = useState<Loader>("fabric");
  const [loaderVersions, setLoaderVersions] = useState<LoaderVersion[] | null>(null);
  const [loaderVersion, setLoaderVersion] = useState("");
  const [name, setName] = useState("");
  // null = tự chọn: Fabulously Optimized nếu có cho bản game này (Fabric), không thì gói cơ bản.
  const [bundle, setBundle] = useState<"fo" | "basic" | "none" | null>(null);
  const [foList, setFoList] = useState<FoRelease[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [horizon, setHorizon] = useState<HorizonStatus | null>(null);

  useEffect(() => {
    api
      .horizonStatus()
      .then(setHorizon)
      .catch(() => {});
  }, []);

  useEffect(() => {
    setVersions(null);
    api
      .listVersions(showSnapshots)
      .then((v) => {
        setVersions(v);
        setGame((g) =>
          g && v.some((x) => x.id === g)
            ? g
            : v.some((x) => x.id === boot.recommendedVersion)
              ? boot.recommendedVersion
              : (v.find((x) => x.kind === "release")?.id ?? ""),
        );
      })
      .catch((e) => {
        setVersions([]);
        toast("error", errorText(e));
      });
  }, [showSnapshots, toast, boot.recommendedVersion]);

  useEffect(() => {
    api
      .foReleases()
      .then(setFoList)
      .catch(() => setFoList([]));
  }, []);

  useEffect(() => {
    if (!game || loader === "vanilla" || loader === "horizon") {
      setLoaderVersions([]);
      setLoaderVersion("");
      return;
    }
    let alive = true;
    setLoaderVersions(null);
    api
      .loaderVersions(loader, game)
      .then((list) => {
        if (!alive) return;
        setLoaderVersions(list);
        setLoaderVersion(list.find((l) => l.stable)?.version ?? list[0]?.version ?? "");
      })
      .catch(() => alive && setLoaderVersions([]));
    return () => {
      alive = false;
    };
  }, [loader, game]);

  const shown = useMemo(
    () => (versions ?? []).filter((v) => v.id.toLowerCase().includes(filter.trim().toLowerCase())),
    [versions, filter],
  );

  const fo = loader === "fabric" ? (foList?.find((f) => f.gameVersion === game) ?? null) : null;
  const choice = bundle === null || (bundle === "fo" && !fo) ? (fo ? "fo" : "basic") : bundle;
  const pack = choice === "fo" ? fo : null;
  const presets = choice === "basic";

  // Horizon chỉ chạy đúng bản Minecraft của bản build (hiện 26.3), không theo bảng phiên bản bên trái.
  const isHorizon = loader === "horizon";
  const gameVersion = isHorizon ? (horizon?.minecraft ?? "26.3") : game;
  const autoName = `${loader === "vanilla" ? "Minecraft" : loaderLabel[loader]} ${gameVersion}`.trim();
  const finalName = name.trim() || (pack ? `Tối ưu sâu ${game}` : autoName);
  const unsupported = loader !== "vanilla" && !isHorizon && loaderVersions !== null && loaderVersions.length === 0;
  const canCreate = !!gameVersion && !busy && !unsupported && loaderVersions !== null;

  const create = async () => {
    setBusy(true);
    try {
      const inst = await api.createInstance({
        name: finalName,
        gameVersion,
        loader,
        loaderVersion: loader === "vanilla" || isHorizon ? null : loaderVersion || null,
        installPresets: presets && loader !== "vanilla" && !isHorizon,
        modpack: pack ? "fo" : null,
      });
      await refreshInstances();
      await selectInstance(inst.id);
      toast(
        "success",
        pack
          ? `Đã tạo ${finalName}. Bấm Chơi để tải game và Fabulously Optimized ${pack.versionNumber}.`
          : `Đã tạo ${finalName}.${presets && loader !== "vanilla" ? " Gói tối ưu đang được cài ở nền." : ""} Bấm Chơi để tải game.`,
      );
      setName("");
      setView("instances");
    } catch (e) {
      toast("error", errorText(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Page
      word="CREATE"
      icon="create"
      eyebrow="Bắt đầu một thế giới mới"
      title="Tạo phiên bản"
      sub="Chọn bản Minecraft và loader. File game chỉ được tải khi bạn bấm Chơi lần đầu."
    >
      <div className={s.layout}>
        {isHorizon ? (
          <section className={cx("card panel", s.horizon)}>
            <div className={s.stepHead}>
              <span className={s.step}>01</span>
              <h2 className="section-title">Bản Minecraft</h2>
            </div>
            <div className={s.horizonBody}>
              <span className={s.bigVer}>{gameVersion}</span>
              <p>
                Horizon chạy cố định bản Minecraft của bản build (hiện <b>{gameVersion}</b>) nên không cần chọn phiên bản.
                {horizon?.installed && horizon.version
                  ? ` Bản build đang cài: ${horizon.version}.`
                  : " Bản build được tải khi bấm Chơi lần đầu (vài phút, khoảng 0,5 GB)."}
              </p>
              <p className={s.warnLine}>
                <Glyph name="key" /> Cần tài khoản Microsoft có bản quyền Minecraft Java.
              </p>
            </div>
          </section>
        ) : (
          <section className={cx("card panel", s.versions)}>
            <div className={s.stepHead}>
              <span className={s.step}>01</span>
              <h2 className="section-title">Bản Minecraft</h2>
              <label className={s.check}>
                <input type="checkbox" checked={showSnapshots} onChange={(e) => setShowSnapshots(e.target.checked)} />
                Snapshot
              </label>
            </div>
            <input className="input" placeholder="Lọc phiên bản (VD: 1.21)" value={filter} onChange={(e) => setFilter(e.target.value)} />
            <div className={s.tableHead}>
              <span>Phiên bản</span>
              <span>Phát hành</span>
              <span>Loại</span>
            </div>
            <div className={s.table} role="listbox" aria-label="Phiên bản Minecraft">
              {versions === null && (
                <div className="empty">
                  <span className="spinner" />
                </div>
              )}
              {shown.map((v) => (
                <button
                  key={v.id}
                  role="option"
                  aria-selected={v.id === game}
                  className={cx(s.tr, v.id === game && s.trActive)}
                  onClick={() => setGame(v.id)}
                >
                  <span className={s.vid}>{v.id}</span>
                  <span className="faint">{new Date(v.releaseTime).toLocaleDateString("vi-VN")}</span>
                  <span>
                    {v.id === boot.recommendedVersion ? (
                      <span className="chip chip-accent" title="Có màn hình chính, server ghim và huy hiệu LunaClient trong game (Fabric)">
                        Khuyên dùng
                      </span>
                    ) : (
                      <span className={cx("chip", v.kind === "release" ? "chip-success" : "chip-warning")}>
                        {v.kind === "release" ? "Chính thức" : "Snapshot"}
                      </span>
                    )}
                  </span>
                </button>
              ))}
              {versions !== null && shown.length === 0 && <div className="empty">Không có phiên bản khớp.</div>}
            </div>
          </section>
        )}

        <section className={cx("card panel", s.form)}>
          <div className={s.stepHead}>
            <span className={s.step}>02</span>
            <h2 className="section-title">Loader &amp; gói cài sẵn</h2>
          </div>

          <div className={s.loaders} role="radiogroup" aria-label="Loader">
            {LOADERS.map((l) => (
              <button key={l} role="radio" aria-checked={loader === l} className={s.loader} onClick={() => setLoader(l)}>
                <LoaderIcon loader={l} size={30} />
                <span className={s.loaderText}>
                  <strong>{loaderLabel[l] ?? l}</strong>
                  <small>{LOADER_INFO[l]?.desc ?? ""}</small>
                </span>
              </button>
            ))}
          </div>

          <div className={s.twoCol}>
            <div className="field">
              <label htmlFor="c-name">Tên</label>
              <input id="c-name" className="input" placeholder={autoName} value={name} onChange={(e) => setName(e.target.value)} />
            </div>
            <div className="field">
              <label htmlFor="c-lv">Phiên bản {loader === "vanilla" || isHorizon ? "loader" : loaderLabel[loader]}</label>
              <select
                id="c-lv"
                className="select"
                value={loaderVersion}
                disabled={loader === "vanilla" || isHorizon || !loaderVersions?.length}
                onChange={(e) => setLoaderVersion(e.target.value)}
              >
                {(loader === "vanilla" || isHorizon) && <option value="">Không cần</option>}
                {loader !== "vanilla" && !isHorizon && loaderVersions === null && <option>Đang tải…</option>}
                {unsupported && <option>Chưa hỗ trợ Minecraft {game}</option>}
                {loaderVersions?.map((l) => (
                  <option key={l.version} value={l.version}>
                    {l.version}
                    {l.stable ? " (khuyên dùng)" : ""}
                  </option>
                ))}
              </select>
            </div>
          </div>

          {loader !== "vanilla" && !isHorizon && (
            <div className="field" role="radiogroup" aria-label="Gói cài sẵn">
              <span className="label">Gói cài sẵn</span>
              <div className={s.presets}>
                {loader === "fabric" && (
                  <label className={s.preset} aria-disabled={!fo}>
                    <input type="radio" name="bundle" disabled={!fo} checked={choice === "fo"} onChange={() => setBundle("fo")} />
                    <Art name="fps" size={34} />
                    <span>
                      <strong>
                        Tối ưu sâu{" "}
                        {fo ? (
                          <span className="chip chip-accent">
                            Fabulously Optimized {fo.versionNumber}
                            {fo.versionType !== "release" ? " (thử nghiệm)" : ""}
                          </span>
                        ) : (
                          <span className="chip">{foList === null ? "Đang kiểm tra…" : `Chưa có cho ${game}`}</span>
                        )}
                      </strong>
                      <small>Modpack Fabulously Optimized từ Modrinth: Sodium, Lithium, Iris, ImmediatelyFast… Tự lên bản mới mỗi lần chơi.</small>
                    </span>
                  </label>
                )}
                <label className={s.preset}>
                  <input type="radio" name="bundle" checked={choice === "basic"} onChange={() => setBundle("basic")} />
                  <Art name="mods" size={34} />
                  <span>
                    <strong>Gói cơ bản</strong>
                    <small>Sodium, Lithium, Iris… và vài shader đẹp. Mỗi file được quét trước khi cài.</small>
                  </span>
                </label>
                <label className={s.preset}>
                  <input type="radio" name="bundle" checked={choice === "none"} onChange={() => setBundle("none")} />
                  <Art name="vanilla" size={34} />
                  <span>
                    <strong>Không cài gì</strong>
                    <small>Tự thêm mod sau ở tab Mod.</small>
                  </span>
                </label>
              </div>
            </div>
          )}

          {isHorizon ? (
            <div className={s.note} data-tone="info">
              Horizon là game Minecraft {gameVersion} viết lại bằng Rust (thử nghiệm). Cần tài khoản Microsoft có bản quyền Minecraft Java; mod
              Java (Fabric/Forge) không dùng được, Horizon có mod riêng (.hmod). Vào server dưới {gameVersion} là chế độ thử nghiệm.
              {horizon?.notice && <small className={s.noticeText}>{horizon.notice}</small>}
            </div>
          ) : loader === "fabric" && boot.ingameVersions.includes(game) ? (
            <div className={s.note} data-tone="ok">
              ☾ Có giao diện LunaClient trong game: màn hình chính, server ghim, huy hiệu ☾.
            </div>
          ) : (
            <div className={s.note}>Giao diện LunaClient trong game hiện chỉ có ở Fabric {boot.ingameVersions.join(", ")}.</div>
          )}

          <div className={s.footer}>
            <div className={s.summary}>
              <span>Sẽ tạo</span>
              <strong className="truncate">{finalName || "—"}</strong>
              <small>
                Minecraft {gameVersion || "?"} · {loaderLabel[loader] ?? loader}
                {loader !== "vanilla" && !isHorizon && loaderVersion ? ` ${loaderVersion}` : ""}
              </small>
            </div>
            <button className="jb" disabled={!canCreate} onClick={create}>
              <b>{busy ? "Đang tạo…" : "Tạo phiên bản"}</b>
              <i>CREATE INSTANCE</i>
              <span className="chev" aria-hidden>
                <span>›››</span>
              </span>
            </button>
          </div>
        </section>
      </div>
    </Page>
  );
}
