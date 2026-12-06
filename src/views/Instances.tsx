"use client";

import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { FolderInput, FolderOpen, Image as ImageIcon, Plus, Puzzle, ScrollText, Search, Settings2, Sparkles, Trash2 } from "lucide-react";
import { useEffect, useMemo, useState, type CSSProperties } from "react";
import { Art } from "@/components/Art";
import { ConfirmDialog } from "@/components/ConfirmDialog";
import { ImportModal } from "@/components/ImportModal";
import { LoaderIcon } from "@/components/LoaderIcon";
import { Modal } from "@/components/Modal";
import { Page } from "@/components/Page";
import { PlayButton } from "@/components/PlayButton";
import { api, errorText, type HorizonStatus, type Instance } from "@/lib/api";
import type { ArtName } from "@/lib/art";
import { cx, loaderLabel, playTime, relativeTime } from "@/lib/format";
import { useStore, type View } from "@/lib/store";
import s from "./instances.module.css";

/** Ghi chú giấy phép / thử nghiệm của Horizon (game Rust) — hỏi một lần, dùng chung cho các thẻ. */
let horizonCache: HorizonStatus | null = null;
export function useHorizonStatus(enabled: boolean): HorizonStatus | null {
  const [st, setSt] = useState<HorizonStatus | null>(horizonCache);
  useEffect(() => {
    if (!enabled || horizonCache) return;
    let alive = true;
    api
      .horizonStatus()
      .then((h) => {
        horizonCache = h;
        if (alive) setSt(h);
      })
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [enabled]);
  return st;
}

function EditModal({ inst, onClose }: { inst: Instance; onClose: () => void }) {
  const { refreshInstances, toast, settings } = useStore();
  const [name, setName] = useState(inst.name);
  const [memory, setMemory] = useState(inst.memoryMb ?? 0);
  const [java, setJava] = useState(inst.javaPath ?? "");
  const [jvm, setJvm] = useState(inst.jvmArgs ?? "");
  const isHorizon = inst.loader === "horizon";
  const [older, setOlder] = useState(!!inst.horizonOlderServers);
  const horizon = useHorizonStatus(isHorizon);

  const save = async () => {
    try {
      await api.updateInstance({
        id: inst.id,
        name,
        memoryMb: memory || null,
        javaPath: java || null,
        jvmArgs: jvm || null,
        ...(isHorizon ? { horizonOlderServers: older } : {}),
      });
      await refreshInstances();
      toast("success", "Đã lưu");
      onClose();
    } catch (e) {
      toast("error", errorText(e));
    }
  };

  return (
    <Modal
      eyebrow="Tuỳ chỉnh phiên bản"
      title={inst.name}
      onClose={onClose}
      footer={
        <>
          <button className="btn btn-ghost" onClick={onClose}>
            Huỷ
          </button>
          <button className="btn btn-primary" onClick={save}>
            Lưu thay đổi
          </button>
        </>
      }
    >
      <div className={s.form}>
        <div className="field">
          <label htmlFor="e-name">Tên</label>
          <input id="e-name" className="input" value={name} onChange={(e) => setName(e.target.value)} />
        </div>
        {!isHorizon && (
          <>
            <div className="field">
              <label htmlFor="e-mem">
                RAM riêng:{" "}
                {memory ? `${(memory / 1024).toFixed(1)} GB` : `theo cài đặt chung (${(settings.memoryMb / 1024).toFixed(1)} GB)`}
              </label>
              <input
                id="e-mem"
                className="range"
                type="range"
                min={0}
                max={16384}
                step={512}
                value={memory}
                style={{ "--p": `${(memory / 16384) * 100}%` } as CSSProperties}
                onChange={(e) => setMemory(Number(e.target.value))}
              />
            </div>
            <div className="field">
              <label htmlFor="e-java">Java riêng</label>
              <div className="row">
                <input id="e-java" className="input" placeholder="Để trống = tự động" value={java} onChange={(e) => setJava(e.target.value)} />
                <button
                  className="btn"
                  onClick={async () => {
                    const f = await openDialog({ filters: [{ name: "Java", extensions: ["exe"] }] });
                    if (typeof f === "string") setJava(f);
                  }}
                >
                  Chọn…
                </button>
              </div>
            </div>
            <div className="field">
              <label htmlFor="e-jvm">Tham số JVM riêng</label>
              <input
                id="e-jvm"
                className="input mono"
                placeholder={settings.jvmArgs || "Để trống = bộ G1 tối ưu RAM mặc định"}
                value={jvm}
                onChange={(e) => setJvm(e.target.value)}
              />
            </div>
          </>
        )}
        {isHorizon && (
          <>
            <div className={s.toggleRow}>
              <div>
                <strong>Vào server cũ hơn {horizon?.minecraft ?? "26.3"} (thử nghiệm)</strong>
                <span className="hint">Cho phép Horizon kết nối server chạy bản Minecraft cũ hơn. Có thể lỗi hiển thị hoặc mất kết nối.</span>
              </div>
              <button
                className="switch"
                role="switch"
                aria-checked={older}
                aria-label="Vào server cũ hơn (thử nghiệm)"
                onClick={() => setOlder((v) => !v)}
              />
            </div>
            <HorizonNote status={horizon} />
          </>
        )}
        <p className="hint">
          Loader: {loaderLabel[inst.loader] ?? inst.loader} {inst.loaderVersion ?? ""} · Id: <span className="mono">{inst.id}</span>
        </p>
      </div>
    </Modal>
  );
}

/** Khung ghi chú Horizon: game viết lại bằng Rust (thử nghiệm), cần tài khoản bản quyền, ghi chú giấy phép. */
export function HorizonNote({ status }: { status: HorizonStatus | null }) {
  return (
    <div className={s.horizonNote}>
      <span className="eyebrow">Horizon · thử nghiệm</span>
      <p>
        Minecraft {status?.minecraft ?? "26.3"} viết lại bằng Rust. Cần tài khoản Microsoft có bản quyền Minecraft Java; mod Java
        (Fabric/Forge) không dùng được — Horizon có mod riêng (.hmod).
        {status?.installed && status.version ? ` Bản build đang cài: ${status.version}${status.validated ? "" : " (chưa chạy lần nào)"}.` : ""}
      </p>
      {status?.notice && <p className={s.notice}>{status.notice}</p>}
    </div>
  );
}

function InstanceCard({ inst, onEdit, index }: { inst: Instance; onEdit: () => void; index: number }) {
  const { selected, selectInstance, refreshInstances, toast, setConsoleFor, launches, setView } = useStore();
  const isRunning = launches[inst.id]?.phase === "running";
  const active = inst.id === selected?.id;
  const isHorizon = inst.loader === "horizon";
  const modded = inst.loader !== "vanilla";

  const go = (v: View) => {
    selectInstance(inst.id);
    setView(v);
  };

  const [confirmDelete, setConfirmDelete] = useState(false);
  const remove = async () => {
    try {
      await api.deleteInstance(inst.id);
      await refreshInstances();
      toast("success", `Đã xoá ${inst.name}`);
    } catch (e) {
      toast("error", errorText(e));
    }
  };

  const loaderText = `${loaderLabel[inst.loader] ?? inst.loader}${inst.loaderVersion ? ` ${inst.loaderVersion.replace(`${inst.gameVersion}-`, "")}` : ""}`;
  const art: ArtName = inst.fo ? "fps" : inst.loader === "vanilla" ? "vanilla" : "modded";

  return (
    <article
      className={cx("card hov", s.card)}
      data-active={active}
      data-loader={inst.loader}
      style={{ animationDelay: `${Math.min(index, 8) * 50}ms` }}
      onClick={() => selectInstance(inst.id)}
    >
      <header className={s.banner}>
        <span className={s.ver} aria-hidden>
          {inst.gameVersion}
        </span>
        <LoaderIcon loader={inst.loader} size={38} />
        <div className={s.bannerText}>
          <span className={s.nameRow}>
            <strong className="truncate">{inst.name}</strong>
            {isRunning ? (
              <span className="chip chip-success">Đang chạy</span>
            ) : active ? (
              <span className="chip chip-accent">Đang chọn</span>
            ) : null}
          </span>
          <span>
            Minecraft {inst.gameVersion} · {loaderText}
          </span>
        </div>
        <Art name={art} size={48} className={s.bannerArt} />
      </header>
      <dl className={s.details}>
        <div>
          <dt>Chơi gần nhất</dt>
          <dd>{relativeTime(inst.lastPlayed)}</dd>
        </div>
        <div>
          <dt>Đã chơi</dt>
          <dd>{playTime(inst.playTimeSecs)}</dd>
        </div>
        <div>
          <dt>RAM</dt>
          <dd>{isHorizon ? "Tự quản lý" : inst.memoryMb ? `${(inst.memoryMb / 1024).toFixed(1)} GB riêng` : "Mặc định"}</dd>
        </div>
        <div>
          <dt>{inst.fo ? "Gói tối ưu" : "Loại"}</dt>
          <dd>{inst.fo ? `FO ${inst.fo.versionNumber}` : isHorizon ? "Rust (thử nghiệm)" : modded ? "Có mod" : "Nguyên bản"}</dd>
        </div>
      </dl>
      <footer className={s.actions} onClick={(e) => e.stopPropagation()}>
        <PlayButton instance={inst} compact />
        {modded && (
          <button className="btn btn-sm" onClick={() => go("mods")}>
            <Puzzle /> Mod
          </button>
        )}
        <button className="btn btn-sm" title="Resource pack" onClick={() => go("resourcepacks")}>
          <ImageIcon /> Pack
        </button>
        {modded && (
          <button className="btn btn-sm" onClick={() => go("shaders")}>
            <Sparkles /> Shader
          </button>
        )}
        <div className="grow" />
        <button className="btn btn-sm btn-icon btn-ghost" title="Mở thư mục" aria-label="Mở thư mục" onClick={() => api.openInstanceFolder(inst.id)}>
          <FolderOpen />
        </button>
        <button className="btn btn-sm btn-icon btn-ghost" title="Console / log" aria-label="Console" onClick={() => setConsoleFor(inst.id)}>
          <ScrollText />
        </button>
        <button className="btn btn-sm btn-icon btn-ghost" title="Tuỳ chỉnh" aria-label="Tuỳ chỉnh" onClick={onEdit}>
          <Settings2 />
        </button>
        <button
          className="btn btn-sm btn-icon btn-danger"
          title="Xoá"
          aria-label="Xoá"
          disabled={isRunning}
          onClick={() => setConfirmDelete(true)}
        >
          <Trash2 />
        </button>
        {confirmDelete && (
          <ConfirmDialog title="Xoá phiên bản" confirmLabel="Xoá" danger onConfirm={remove} onClose={() => setConfirmDelete(false)}>
            Xoá <strong>{inst.name}</strong>? Toàn bộ thế giới, mod và cài đặt trong phiên bản này sẽ mất, không lấy lại được.
          </ConfirmDialog>
        )}
      </footer>
    </article>
  );
}

export function Instances() {
  const { instances, setView } = useStore();
  const [editing, setEditing] = useState<Instance | null>(null);
  const [importing, setImporting] = useState(false);
  const [filter, setFilter] = useState("");
  const shown = useMemo(() => {
    const q = filter.trim().toLowerCase();
    return q ? instances.filter((i) => `${i.name} ${i.gameVersion} ${i.loader}`.toLowerCase().includes(q)) : instances;
  }, [instances, filter]);

  return (
    <Page
      word="LIBRARY"
      icon="instances"
      eyebrow="Thư viện của bạn"
      title="Phiên bản"
      sub="Mỗi phiên bản có mod, thế giới và cài đặt riêng."
      actions={
        <>
          <button className="btn" title="Mang mod và cài đặt từ Minecraft Launcher, Prism, CurseForge… sang" onClick={() => setImporting(true)}>
            <FolderInput /> Nhập từ launcher khác
          </button>
          <button className="btn btn-primary" onClick={() => setView("create")}>
            <Plus /> Tạo phiên bản
          </button>
        </>
      }
    >
      {instances.length > 3 && (
        <div className={s.toolbar}>
          <div className={s.search}>
            <Search />
            <input className="input" placeholder="Tìm phiên bản…" value={filter} onChange={(e) => setFilter(e.target.value)} />
          </div>
          <span className="faint">
            {shown.length}/{instances.length} phiên bản
          </span>
        </div>
      )}
      {instances.length === 0 ? (
        <div className="card empty">
          Bạn chưa có phiên bản nào.
          <button className="btn btn-primary" onClick={() => setView("create")}>
            <Plus /> Tạo ngay
          </button>
        </div>
      ) : (
        <div className={s.list}>
          {shown.map((i, n) => (
            <InstanceCard key={i.id} inst={i} index={n} onEdit={() => setEditing(i)} />
          ))}
          {shown.length === 0 && <div className="card empty">Không có phiên bản khớp “{filter}”.</div>}
        </div>
      )}
      {editing && <EditModal inst={editing} onClose={() => setEditing(null)} />}
      {importing && <ImportModal onClose={() => setImporting(false)} />}
    </Page>
  );
}
