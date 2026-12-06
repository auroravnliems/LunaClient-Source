"use client";

import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import { Check, Download, ExternalLink, FilePlus2, FolderOpen, PackageOpen, Search, ShieldCheck, Trash2, Upload } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Page } from "@/components/Page";
import { ScanReportModal, VerdictChip } from "@/components/ScanReportModal";
import {
  api,
  errorText,
  inTauri,
  type ContentKind,
  type HorizonModKind,
  type InstallReport,
  type InstalledItem,
  type ProjectHit,
  type ScanReport,
  type Source,
} from "@/lib/api";
import type { ArtName } from "@/lib/art";
import { compactNumber, cx, fileSize, loaderLabel } from "@/lib/format";
import { useStore } from "@/lib/store";
import s from "./content.module.css";

const TEXT: Record<ContentKind, { eyebrow: string; title: string; sub: string; ext: string; word: string; icon: ArtName }> = {
  mod: { eyebrow: "Tiện ích của bạn", title: "Mod", sub: "Thêm tính năng, tối ưu FPS, giao diện mới.", ext: "jar", word: "MODS", icon: "mods" },
  resourcepack: {
    eyebrow: "Trang trí thế giới",
    title: "Resource pack",
    sub: "Đổi texture, âm thanh, giao diện trong game.",
    ext: "zip",
    word: "PACKS",
    icon: "resourcepacks",
  },
  shader: {
    eyebrow: "Ánh sáng & bóng đổ",
    title: "Shader",
    sub: "Ánh sáng và bóng đổ đẹp hơn (cần Iris hoặc OptiFine).",
    ext: "zip",
    word: "SHADERS",
    icon: "shaders",
  },
};

/** Nhãn loại mod Horizon. */
const HORIZON_KIND: Record<HorizonModKind, string> = {
  content: "Nội dung",
  wasm: "WebAssembly",
  native: "Native (Rust)",
  legacy: "Định dạng cũ",
  invalid: "Hỏng",
};

const PAGE = 20;
/** Kết quả hỏi proxy CurseForge, giữ suốt phiên launcher (null = chưa hỏi). */
let cfAvailableCache: boolean | null = null;

export function Content({ kind }: { kind: ContentKind }) {
  const { instances, selected, toast, boot, refreshInstances } = useStore();
  const [instanceId, setInstanceId] = useState(selected?.id ?? "");
  const [tab, setTab] = useState<"installed" | "browse">("installed");
  const [installed, setInstalled] = useState<InstalledItem[] | null>(null);
  const [reports, setReports] = useState<ScanReport[] | null>(null);
  const [scanMap, setScanMap] = useState<Record<string, ScanReport>>({});
  const [scanning, setScanning] = useState(false);
  const [dragging, setDragging] = useState(false);
  const inst = instances.find((i) => i.id === instanceId) ?? null;
  const t = TEXT[kind];
  // Horizon (game Rust): mod Java không dùng được → không tìm/cài mod từ Modrinth; mod riêng .hmod
  // (nội dung/WebAssembly ở horizon-mods, native ở horizon-native-mods — launcher tự đặt đúng chỗ).
  const horizonMods = inst?.loader === "horizon" && kind === "mod";
  const ext = horizonMods ? "hmod" : t.ext;

  useEffect(() => {
    if (!instanceId && selected) setInstanceId(selected.id);
  }, [selected, instanceId]);
  useEffect(() => {
    if (horizonMods) setTab("installed");
  }, [horizonMods]);

  const reload = useCallback(async () => {
    if (!instanceId) return;
    try {
      setInstalled(await api.listInstalled(instanceId, kind));
    } catch (e) {
      toast("error", errorText(e));
    }
  }, [instanceId, kind, toast]);

  useEffect(() => {
    setInstalled(null);
    setScanMap({});
    reload();
  }, [reload]);

  const showReport = useCallback(
    (r: InstallReport) => {
      if (r.installed.length) toast("success", `Đã cài: ${r.installed.join(", ")}`);
      r.errors.forEach((e) => toast("warning", e));
      if (r.blocked.length || r.warnings.length) setReports([...r.blocked, ...r.warnings]);
    },
    [toast],
  );

  const importFiles = useCallback(
    async (files: string[]) => {
      if (!instanceId || !files.length) return;
      try {
        showReport(await api.importContent(instanceId, kind, files));
        await reload();
      } catch (e) {
        toast("error", errorText(e));
      }
    },
    [instanceId, kind, reload, showReport, toast],
  );

  // Kéo thả file từ Explorer vào cửa sổ (mod Horizon nhận cả .hnmod để báo rõ là định dạng cũ).
  useEffect(() => {
    if (!inTauri) return;
    const un = getCurrentWebview().onDragDropEvent((e) => {
      if (e.payload.type === "enter" || e.payload.type === "over") setDragging(true);
      else if (e.payload.type === "leave") setDragging(false);
      else if (e.payload.type === "drop") {
        setDragging(false);
        const exts = horizonMods ? [".hmod", ".hnmod"] : [`.${ext}`];
        importFiles(e.payload.paths.filter((p) => exts.some((x) => p.toLowerCase().endsWith(x))));
      }
    });
    return () => {
      un.then((f) => f());
    };
  }, [importFiles, ext, horizonMods]);

  const pickFiles = async () => {
    const files = await openDialog({
      multiple: true,
      filters: [{ name: horizonMods ? "Mod Horizon" : t.title, extensions: horizonMods ? ["hmod", "hnmod"] : [ext] }],
    });
    if (Array.isArray(files)) importFiles(files);
  };

  const scan = async () => {
    if (!instanceId) return;
    setScanning(true);
    try {
      const res = await api.scanInstance(instanceId);
      setScanMap(Object.fromEntries(res.map((r) => [r.file, r])));
      const bad = res.filter((r) => r.verdict !== "safe");
      if (bad.length) setReports(bad);
      else toast("success", `Đã quét ${res.length} mod: không phát hiện gì bất thường.`);
    } catch (e) {
      toast("error", errorText(e));
    } finally {
      setScanning(false);
    }
  };

  if (!instances.length) {
    return (
      <Page word={t.word} icon={t.icon} eyebrow={t.eyebrow} title={t.title} sub={t.sub}>
        <div className="card empty">
          <PackageOpen /> Hãy tạo một phiên bản trước.
        </div>
      </Page>
    );
  }

  const needsLoader = inst?.loader === "vanilla" && kind !== "resourcepack";
  const folder = kind === "mod" ? (horizonMods ? "horizon-mods" : "mods") : kind === "shader" ? "shaderpacks" : "resourcepacks";

  return (
    <Page
      word={t.word}
      icon={t.icon}
      eyebrow={t.eyebrow}
      title={t.title}
      sub={t.sub}
      actions={
        <select
          className="select"
          style={{ width: 250 }}
          aria-label="Phiên bản"
          value={instanceId}
          onChange={(e) => setInstanceId(e.target.value)}
        >
          {instances.map((i) => (
            <option key={i.id} value={i.id}>
              {i.name} · {i.gameVersion} {loaderLabel[i.loader] ?? i.loader}
            </option>
          ))}
        </select>
      }
    >
      <div className={s.tabs}>
        <div className="seg" role="tablist">
          <button role="tab" aria-pressed={tab === "installed"} onClick={() => setTab("installed")}>
            Đã cài{installed ? ` (${installed.length})` : ""}
          </button>
          {!horizonMods && (
            <button role="tab" aria-pressed={tab === "browse"} onClick={() => setTab("browse")}>
              Khám phá
            </button>
          )}
        </div>
        <span className={s.tabLine} />
        <span className={s.tabHint}>
          {inst ? `${inst.name} · Minecraft ${inst.gameVersion}` : ""}
        </span>
      </div>

      {needsLoader && (
        <div className={s.notice}>
          Phiên bản Vanilla không chạy được {kind === "mod" ? "mod" : "shader"}. Hãy tạo phiên bản Fabric/Quilt/NeoForge
          {kind === "shader" ? " (gói mặc định có sẵn Iris)" : ""}.
        </div>
      )}
      {horizonMods && (
        <div className={s.notice} data-tone="info">
          Horizon là bản Minecraft viết lại bằng Rust: mod Java (Fabric/Forge) không dùng được nên không có mục Khám phá.
          Horizon dùng mod riêng .hmod — bấm Thêm từ máy hoặc kéo thả, launcher tự đặt đúng thư mục và bật mod.
          Mod nội dung và WebAssembly chạy ngay; mod native (mã Rust, chạy với quyền của bạn) cần biên dịch vào game.
          Tệp .hnmod là định dạng cũ Horizon đã bỏ.
        </div>
      )}

      {tab === "installed" ? (
        <div>
          <div className={s.toolbar}>
            <button className="btn" onClick={pickFiles}>
              <FilePlus2 /> Thêm từ máy
            </button>
            <button className="btn" onClick={() => api.openInstanceFolder(instanceId, folder)}>
              <FolderOpen /> {horizonMods ? "Mở thư mục mod Horizon" : "Mở thư mục"}
            </button>
            {kind === "mod" && !horizonMods && (
              <button className="btn" onClick={scan} disabled={scanning}>
                {scanning ? <span className="spinner" /> : <ShieldCheck />} Quét mod độc hại
              </button>
            )}
            <span className={s.dropHint}>Có thể kéo thả file .{ext} vào đây</span>
          </div>
          <InstalledList
            items={installed}
            kind={kind}
            instanceId={instanceId}
            scanMap={scanMap}
            onChanged={reload}
            onBrowse={horizonMods ? undefined : () => setTab("browse")}
          />
        </div>
      ) : (
        inst && (
          <Browse
            kind={kind}
            instanceId={instanceId}
            installedIds={new Set((installed ?? []).map((i) => i.meta?.projectId).filter(Boolean) as string[])}
            curseforge={boot.curseforgeConfigured}
            onInstalled={async (r) => {
              showReport(r);
              await reload();
              await refreshInstances();
            }}
          />
        )
      )}

      {dragging && (
        <div className={s.drop} data-static>
          <Upload />
          <b>Thả để thêm vào {inst?.name}</b>
          <small>Chỉ nhận file .{ext}</small>
        </div>
      )}
      {reports && <ScanReportModal reports={reports} onClose={() => setReports(null)} />}
    </Page>
  );
}

function InstalledList({
  items,
  kind,
  instanceId,
  scanMap,
  onChanged,
  onBrowse,
}: {
  items: InstalledItem[] | null;
  kind: ContentKind;
  instanceId: string;
  scanMap: Record<string, ScanReport>;
  onChanged: () => void;
  onBrowse?: () => void;
}) {
  const { toast } = useStore();
  const [filter, setFilter] = useState("");
  const shown = useMemo(
    () =>
      (items ?? []).filter((i) =>
        (i.horizon?.name || i.meta?.title || i.filename).toLowerCase().includes(filter.trim().toLowerCase()),
      ),
    [items, filter],
  );

  if (items === null)
    return (
      <div className="empty">
        <span className="spinner" />
      </div>
    );
  if (!items.length) {
    return (
      <div className="card empty">
        <PackageOpen />
        Chưa có gì ở đây.
        {onBrowse && (
          <button className="btn btn-primary btn-sm" onClick={onBrowse}>
            <Search /> Tìm để cài
          </button>
        )}
      </div>
    );
  }

  const act = async (fn: () => Promise<void>) => {
    try {
      await fn();
      onChanged();
    } catch (e) {
      toast("error", errorText(e));
    }
  };

  return (
    <>
      {items.length > 8 && (
        <input className="input" style={{ marginBottom: 10 }} placeholder="Lọc theo tên…" value={filter} onChange={(e) => setFilter(e.target.value)} />
      )}
      <div className={s.list}>
        {shown.map((i, n) => {
          const scan = scanMap[i.filename];
          const hz = i.horizon;
          const title = hz?.name || i.meta?.title || i.filename.replace(/\.disabled$/, "");
          // Mod Horizon định dạng cũ/hỏng: không bật được, chỉ gỡ.
          const locked = hz?.kind === "legacy" || hz?.kind === "invalid";
          return (
            <div
              key={i.filename}
              className={cx("card hov", s.item, !i.enabled && s.disabled)}
              style={{ animationDelay: `${Math.min(n, 12) * 30}ms` }}
            >
              {i.meta?.iconUrl ? <img className={s.thumb} src={i.meta.iconUrl} alt="" /> : <span className={s.thumb}>{title.slice(0, 1)}</span>}
              <div className="grow">
                <div className="row" style={{ gap: 8 }}>
                  <strong className={cx("truncate", s.name)}>{title}</strong>
                  {hz && <span className="chip">{HORIZON_KIND[hz.kind]}</span>}
                  {scan && <VerdictChip report={scan} />}
                  {!i.enabled && !locked && <span className="chip">Đang tắt</span>}
                </div>
                <div className={cx("truncate", s.sub)}>
                  {i.meta ? `${i.meta.version} · ` : hz?.version ? `${hz.version} · ` : ""}
                  {hz ? `${hz.folder}/` : ""}
                  {i.filename}
                  {i.size ? ` · ${fileSize(i.size)}` : ""}
                </div>
                {hz?.problem && (
                  <div className={s.problem} title={hz.problem}>
                    {hz.problem}
                  </div>
                )}
              </div>
              <button
                className="switch"
                role="switch"
                disabled={locked}
                aria-checked={i.enabled}
                aria-label={i.enabled ? "Đang bật — bấm để tắt" : "Đang tắt — bấm để bật"}
                onClick={() => act(() => api.toggleContent(instanceId, kind, i.filename, !i.enabled))}
              />
              <button
                className="btn btn-icon btn-sm btn-danger"
                title="Gỡ"
                aria-label="Gỡ"
                onClick={() => act(() => api.removeContent(instanceId, kind, i.filename))}
              >
                <Trash2 />
              </button>
            </div>
          );
        })}
      </div>
    </>
  );
}

function Browse({
  kind,
  instanceId,
  installedIds,
  curseforge,
  onInstalled,
}: {
  kind: ContentKind;
  instanceId: string;
  installedIds: Set<string>;
  curseforge: boolean;
  onInstalled: (r: InstallReport) => Promise<void>;
}) {
  const { toast } = useStore();
  const [source, setSource] = useState<Source>("modrinth");
  // Proxy CurseForge chưa có khoá (hoặc mất mạng) thì ẩn hẳn nút CurseForge, chỉ còn Modrinth.
  const [cfReady, setCfReady] = useState(curseforge || cfAvailableCache === true);
  useEffect(() => {
    if (curseforge || cfAvailableCache !== null) return;
    let alive = true;
    api
      .curseforgeAvailable()
      .then((ok) => {
        cfAvailableCache = ok;
        if (alive) setCfReady(ok);
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [curseforge]);
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState("relevance");
  const [hits, setHits] = useState<ProjectHit[]>([]);
  const [total, setTotal] = useState(0);
  const [loading, setLoading] = useState(false);
  const [installing, setInstalling] = useState<Set<string>>(new Set());
  const [done, setDone] = useState<Set<string>>(new Set());
  const seq = useRef(0);

  const load = useCallback(
    async (offset: number) => {
      const my = ++seq.current;
      setLoading(true);
      try {
        const r = await api.searchContent({ source, kind, query, instanceId, offset, limit: PAGE, sort });
        if (my !== seq.current) return;
        setHits((h) => (offset === 0 ? r.hits : [...h, ...r.hits]));
        setTotal(r.total);
      } catch (e) {
        if (my === seq.current) {
          toast("error", errorText(e));
          if (offset === 0) setHits([]);
        }
      } finally {
        if (my === seq.current) setLoading(false);
      }
    },
    [source, kind, query, instanceId, sort, toast],
  );

  // Gõ xong 350ms mới tìm để không gọi API liên tục.
  useEffect(() => {
    if (source === "curseforge" && !cfReady) {
      setHits([]);
      return;
    }
    const timer = window.setTimeout(() => load(0), 350);
    return () => window.clearTimeout(timer);
  }, [load, source, cfReady]);

  const install = async (hit: ProjectHit) => {
    setInstalling((s) => new Set(s).add(hit.id));
    try {
      const r = await api.installContent(instanceId, hit.source, kind, hit.id);
      if (r.installed.length) setDone((d) => new Set(d).add(hit.id));
      await onInstalled(r);
    } catch (e) {
      const msg = errorText(e);
      const url = msg.match(/https?:\/\/\S+/)?.[0];
      toast("error", msg, url ? { label: "Mở trang tải", run: () => openUrl(url) } : undefined);
    } finally {
      setInstalling((s) => {
        const n = new Set(s);
        n.delete(hit.id);
        return n;
      });
    }
  };

  return (
    <div>
      <div className={s.toolbar}>
        {cfReady && (
          <div className="seg">
            <button aria-pressed={source === "modrinth"} onClick={() => setSource("modrinth")}>
              Modrinth
            </button>
            <button aria-pressed={source === "curseforge"} onClick={() => setSource("curseforge")}>
              CurseForge
            </button>
          </div>
        )}
        <div className={s.search}>
          <Search />
          <input
            className="input"
            placeholder={`Tìm ${TEXT[kind].title.toLowerCase()}…`}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            autoFocus
          />
        </div>
        <select className="select" style={{ width: 160 }} aria-label="Sắp xếp" value={sort} onChange={(e) => setSort(e.target.value)}>
          <option value="relevance">Liên quan nhất</option>
          <option value="downloads">Tải nhiều nhất</option>
        </select>
      </div>

      {source === "curseforge" && !cfReady ? (
        <div className="card empty">CurseForge tạm thời chưa dùng được. Hãy tìm trên Modrinth.</div>
      ) : (
        <>
          <div className={s.grid}>
            {hits.map((h, n) => {
              const isInstalled = installedIds.has(h.id) || done.has(h.id);
              const busy = installing.has(h.id);
              return (
                <div
                  key={`${h.source}-${h.id}`}
                  className={cx("card hov", s.hit)}
                  style={{ animationDelay: `${Math.min(n % PAGE, 12) * 30}ms` }}
                >
                  {h.iconUrl ? (
                    <img className={s.thumbLg} src={h.iconUrl} alt="" loading="lazy" />
                  ) : (
                    <span className={s.thumbLg}>{h.title.slice(0, 1)}</span>
                  )}
                  <div className={s.hitBody}>
                    <div className={s.hitHead}>
                      <strong className="truncate">{h.title}</strong>
                      <span className="faint truncate">bởi {h.author}</span>
                    </div>
                    <p className={s.desc}>{h.description}</p>
                    <div className={s.hitFoot}>
                      <span className={s.downloads}>
                        <Download /> {compactNumber(h.downloads)}
                      </span>
                      {h.categories.slice(0, 2).map((c) => (
                        <span key={c} className="chip">
                          {c}
                        </span>
                      ))}
                      <div className="grow" />
                      {h.pageUrl && (
                        <button className="btn btn-ghost btn-sm btn-icon" title="Mở trang" aria-label="Mở trang" onClick={() => openUrl(h.pageUrl)}>
                          <ExternalLink />
                        </button>
                      )}
                      <button
                        className={cx("btn btn-sm", !isInstalled && "btn-primary")}
                        disabled={busy || isInstalled}
                        onClick={() => install(h)}
                      >
                        {busy ? <span className="spinner" /> : isInstalled ? <Check /> : <Download />}
                        {busy ? "Đang cài" : isInstalled ? "Đã cài" : "Cài"}
                      </button>
                    </div>
                  </div>
                </div>
              );
            })}
          </div>
          {loading && (
            <div className="empty">
              <span className="spinner" />
            </div>
          )}
          {!loading && hits.length === 0 && <div className="card empty">Không tìm thấy kết quả phù hợp.</div>}
          {!loading && hits.length > 0 && hits.length < total && (
            <div style={{ display: "flex", justifyContent: "center", marginTop: 16 }}>
              <button className="btn" onClick={() => load(hits.length)}>
                Tải thêm · còn {total - hits.length}
              </button>
            </div>
          )}
        </>
      )}
    </div>
  );
}
