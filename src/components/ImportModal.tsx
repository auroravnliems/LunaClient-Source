"use client";

import { CircleAlert, CircleCheck, Download } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api, errorText, inTauri } from "@/lib/api";
import { fileSize, loaderLabel } from "@/lib/format";
import { hasSettings, importApi, type DetectedInstance, type DetectedSource, type ImportProgress, type ImportReport, type ImportSettings } from "@/lib/importApi";
import { useStore } from "@/lib/store";
import { LoaderIcon } from "./LoaderIcon";
import { Modal } from "./Modal";
import s from "./import.module.css";

const stageLabel: Record<ImportProgress["stage"], string> = {
  instance: "Đang tạo phiên bản",
  check: "Đang kiểm tra mod",
  mods: "Đang chép mod",
  settings: "Đang chép cài đặt",
  saves: "Đang chép thế giới",
};

const originNote = { metadata: "", mods: "suy ra từ mod", unknown: "" } as const;

/** Có mang sang được và đã đủ thông tin (bản Minecraft) chưa. */
const selectable = (i: DetectedInstance) => !i.blocked;

function InstanceRow({
  inst,
  on,
  version,
  versions,
  onToggle,
  onVersion,
}: {
  inst: DetectedInstance;
  on: boolean;
  version: string;
  versions: string[] | null;
  onToggle: (v: boolean) => void;
  onVersion: (v: string) => void;
}) {
  const needVersion = !inst.gameVersion;
  const st = inst.settings;
  return (
    <div className={s.row} data-on={on} data-blocked={!selectable(inst)}>
      <label className={s.pick}>
        <input type="checkbox" checked={on} disabled={!selectable(inst)} onChange={(e) => onToggle(e.target.checked)} />
        <LoaderIcon loader={inst.loader} size={34} />
        <span className={s.info}>
          <strong className="truncate">{inst.name}</strong>
          <span className={s.meta}>
            {inst.gameVersion ? `Minecraft ${inst.gameVersion}` : "Chưa rõ phiên bản"}
            {inst.gameVersion && originNote[inst.versionOrigin] && <span className={s.origin}>({originNote[inst.versionOrigin]})</span>}
            {" · "}
            {loaderLabel[inst.loader]}
            {" · "}
            {inst.modCount > 0
              ? `${inst.modCount} mod${inst.disabledModCount ? ` (+${inst.disabledModCount} đang tắt)` : ""}`
              : "không có mod"}
          </span>
          {hasSettings(inst) && (
            <span className={s.chips}>
              {st.options && <span className="chip">Cài đặt game</span>}
              {st.servers && <span className="chip">Danh sách server</span>}
              {st.config && <span className="chip">Config mod</span>}
              {st.resourcePacks > 0 && <span className="chip">{st.resourcePacks} resource pack</span>}
              {st.shaderPacks > 0 && <span className="chip">{st.shaderPacks} shader</span>}
            </span>
          )}
          {inst.note && <span className={s.meta}>{inst.note}</span>}
          {inst.blocked && <span className={s.warn}>Không mang sang được: {inst.blocked}</span>}
        </span>
      </label>
      <div className={`${s.side} ${on && needVersion && !version ? s.needVersion : ""}`}>
        <span>{fileSize(inst.size)}</span>
        {needVersion && selectable(inst) && (
          <>
            {versions && versions.length > 0 ? (
              <select className="select" aria-label={`Bản Minecraft của ${inst.name}`} value={version} onChange={(e) => onVersion(e.target.value)}>
                <option value="">Chọn bản Minecraft…</option>
                {versions.map((v) => (
                  <option key={v} value={v}>
                    {v}
                  </option>
                ))}
              </select>
            ) : (
              <input
                className="input"
                aria-label={`Bản Minecraft của ${inst.name}`}
                placeholder="Bản Minecraft, vd. 1.21.4"
                value={version}
                onChange={(e) => onVersion(e.target.value.trim())}
              />
            )}
          </>
        )}
      </div>
    </div>
  );
}

/**
 * Mang mod + cài đặt từ launcher/client khác sang.
 * - `auto`: hiện tự động lần đầu (có nút "Để sau" / "Không hỏi lại"); `initial` là kết quả dò đã có sẵn.
 * - Không `auto`: mở bằng nút "Nhập từ launcher khác" ở trang Phiên bản, tự dò khi mở.
 */
export function ImportModal({ initial, auto, onClose }: { initial?: DetectedSource[]; auto?: boolean; onClose: () => void }) {
  const { settings, updateSettings, refreshInstances, selectInstance, setView, toast } = useStore();
  const [sources, setSources] = useState<DetectedSource[] | null>(initial ?? null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [picked, setPicked] = useState<Record<string, boolean>>({});
  const [chosen, setChosen] = useState<Record<string, string>>({});
  const [mcList, setMcList] = useState<string[] | null>(null);
  const [copySaves, setCopySaves] = useState(false);
  const [phase, setPhase] = useState<"pick" | "running" | "done">("pick");
  const [progress, setProgress] = useState<ImportProgress | null>(null);
  const [report, setReport] = useState<ImportReport | null>(null);

  const markOffered = useCallback(async () => {
    if ((settings as ImportSettings).importOffered) return;
    const patch: Partial<ImportSettings> = { importOffered: true };
    await updateSettings(patch);
  }, [settings, updateSettings]);

  // Dò (khi mở bằng nút) hoặc nhận kết quả dò sẵn.
  useEffect(() => {
    if (sources) return;
    let cancelled = false;
    importApi
      .detect()
      .then((r) => !cancelled && setSources(r))
      .catch((e) => !cancelled && setLoadError(errorText(e)));
    return () => {
      cancelled = true;
    };
  }, [sources]);

  // Mặc định chọn instance có mod.
  useEffect(() => {
    if (!sources) return;
    const init: Record<string, boolean> = {};
    for (const src of sources) for (const i of src.instances) init[i.id] = selectable(i) && i.modCount > 0;
    setPicked(init);
  }, [sources]);

  const all = useMemo(() => (sources ?? []).flatMap((x) => x.instances), [sources]);
  const needsList = all.some((i) => !i.gameVersion && selectable(i));
  useEffect(() => {
    if (!needsList || mcList) return;
    let cancelled = false;
    api
      .listVersions(false)
      .then((v) => !cancelled && setMcList(v.map((x) => x.id)))
      .catch(() => !cancelled && setMcList([]));
    return () => {
      cancelled = true;
    };
  }, [needsList, mcList]);

  const chosenList = all.filter((i) => picked[i.id] && selectable(i));
  const missingVersion = chosenList.some((i) => !i.gameVersion && !chosen[i.id]);
  const withSaves = chosenList.filter((i) => i.saveCount > 0);
  const totalSize = chosenList.reduce((n, i) => n + i.size, 0);
  const totalMods = chosenList.reduce((n, i) => n + i.modCount, 0);
  const savesSize = withSaves.reduce((n, i) => n + i.savesSize, 0);

  const start = async () => {
    setPhase("running");
    setProgress(null);
    const unlisten = await importApi.progress(setProgress);
    try {
      void markOffered();
      const r = await importApi.run({
        items: chosenList.map((i) => ({ id: i.id, gameVersion: i.gameVersion ? null : chosen[i.id] })),
        copySaves,
      });
      setReport(r);
      setPhase("done");
      await refreshInstances();
      const first = r.instances.find((x) => x.instance)?.instance;
      if (first) await selectInstance(first.id);
      const ok = r.instances.filter((x) => x.instance && !x.error).length;
      if (ok > 0) toast("success", `Đã mang ${ok} phiên bản sang`);
    } catch (e) {
      toast("error", errorText(e));
      setPhase("pick");
    } finally {
      unlisten();
    }
  };

  const never = async () => {
    await markOffered();
    onClose();
  };

  const busy = phase === "running";
  const pct = progress ? Math.round((((progress.index - 1) + (progress.of > 0 ? progress.done / progress.of : 0)) / progress.total) * 100) : 0;

  let footer;
  if (phase === "pick") {
    footer = (
      <>
        <span className={s.summary}>
          {chosenList.length > 0 && `${chosenList.length} phiên bản · ${totalMods} mod · ${fileSize(totalSize)}`}
        </span>
        {auto ? (
          <>
            <button className="btn btn-ghost" onClick={never}>
              Không hỏi lại
            </button>
            <button className="btn" onClick={onClose}>
              Để sau
            </button>
          </>
        ) : (
          <button className="btn" onClick={onClose}>
            Đóng
          </button>
        )}
        <button className="btn btn-primary" disabled={chosenList.length === 0 || missingVersion} onClick={start}>
          <Download /> Tạo phiên bản &amp; mang sang
        </button>
      </>
    );
  } else if (phase === "done") {
    const created = report?.instances.some((x) => x.instance);
    footer = (
      <>
        {created && (
          <button
            className="btn"
            onClick={() => {
              setView("instances");
              onClose();
            }}
          >
            Xem phiên bản
          </button>
        )}
        <button className="btn btn-primary" onClick={onClose}>
          Xong
        </button>
      </>
    );
  }

  return (
    <Modal eyebrow="Nhập từ launcher khác" title="Mang mod và cài đặt từ launcher khác sang" onClose={busy ? () => {} : onClose} footer={footer} wide>
      {phase === "pick" && (
        <>
          {!sources && !loadError && (
            <div className={s.state}>
              <span className="spinner" /> Đang tìm các launcher khác trên máy…
            </div>
          )}
          {loadError && <div className={s.state}>Không dò được: {loadError}</div>}
          {sources && all.length === 0 && (
            <div className={s.state}>Không thấy launcher nào khác có mod hoặc cài đặt để mang sang.</div>
          )}
          {sources && all.length > 0 && (
            <>
              <p className={s.intro}>
                {auto ? "Mình thấy bạn đã dùng các launcher dưới đây. " : ""}
                Chọn phiên bản muốn mang sang — mỗi mục thành một phiên bản riêng, giữ nguyên mod và cài đặt. Launcher cũ không bị thay đổi
                gì, và tài khoản đăng nhập của chúng sẽ không bao giờ được sao chép.
              </p>
              {sources.map((src) => (
                <section key={src.id} className={s.source}>
                  <h3 className={s.sourceHead}>
                    {src.name} <span className="faint">· {src.instances.length}</span>
                  </h3>
                  <div className={s.list}>
                    {src.instances.map((i) => (
                      <InstanceRow
                        key={i.id}
                        inst={i}
                        on={!!picked[i.id]}
                        version={chosen[i.id] ?? ""}
                        versions={mcList}
                        onToggle={(v) => setPicked((p) => ({ ...p, [i.id]: v }))}
                        onVersion={(v) => setChosen((p) => ({ ...p, [i.id]: v }))}
                      />
                    ))}
                  </div>
                </section>
              ))}
              <div className={s.options}>
                <label className={s.check}>
                  <input type="checkbox" checked={copySaves} disabled={withSaves.length === 0} onChange={(e) => setCopySaves(e.target.checked)} />
                  <span>
                    Mang cả thế giới chơi đơn
                    <small>
                      {withSaves.length > 0
                        ? `${withSaves.reduce((n, i) => n + i.saveCount, 0)} thế giới, khoảng ${fileSize(savesSize)} — nặng nên mặc định tắt`
                        : "Các mục đã chọn không có thế giới nào"}
                    </small>
                  </span>
                </label>
                {missingVersion && <small className="faint">Hãy chọn bản Minecraft cho các mục còn để trống ở trên.</small>}
              </div>
            </>
          )}
        </>
      )}

      {phase === "running" && (
        <div className={s.running} role="status" aria-live="polite">
          <p className={s.runTitle}>
            {progress ? `Đang xử lý ${progress.index}/${progress.total}: ${progress.name}` : "Đang bắt đầu…"}
          </p>
          <p className={s.runStage}>
            {progress ? stageLabel[progress.stage] : ""}
            {progress && progress.of > 1 ? ` — ${progress.done}/${progress.of}` : ""}
          </p>
          <div className={s.bar}>
            <span style={{ width: `${pct}%` }} />
          </div>
        </div>
      )}

      {phase === "done" && report && (
        <>
          {report.instances.map((r, idx) => (
            <div key={idx} className={s.result} data-error={!!r.error}>
              <div className={s.resultHead}>
                {r.error ? <CircleAlert /> : <CircleCheck />}
                <strong className="truncate">{r.instance?.name ?? r.name}</strong>
                <span className="faint">từ {r.source}</span>
              </div>
              {r.error && <p className={s.errorText}>{r.error}</p>}
              {r.instance && (
                <p className={s.counts}>
                  {r.modsCopied} mod · {r.settingsCopied} file cài đặt
                  {r.worldsCopied > 0 ? ` · ${r.worldsCopied} thế giới` : ""}
                  {r.skipped.length + r.skippedMore > 0 ? ` · bỏ qua ${r.skipped.length + r.skippedMore} mục` : ""}
                </p>
              )}
              {r.notes.length > 0 && (
                <ul className={s.notes}>
                  {r.notes.map((n) => (
                    <li key={n}>{n}</li>
                  ))}
                </ul>
              )}
              {r.skipped.length > 0 && (
                <details className={s.skipped}>
                  <summary>Xem các mục đã bỏ qua và lý do</summary>
                  <ul>
                    {r.skipped.map((k, n) => (
                      <li key={n}>
                        <code>{k.file}</code> — {k.reason}
                      </li>
                    ))}
                    {r.skippedMore > 0 && <li>…và {r.skippedMore} mục khác</li>}
                  </ul>
                </details>
              )}
            </div>
          ))}
        </>
      )}
    </Modal>
  );
}

/**
 * Lần đầu mở (hoặc chưa từng được hỏi): dò ngầm các launcher khác, có gì thì mới hiện hộp thoại.
 * Không dò được / không có gì → im lặng, lần mở sau dò lại (cờ `importOffered` chỉ đặt khi người chơi đã trả lời).
 */
export function ImportOffer() {
  const { settings, whatsNew, updating, view } = useStore();
  const [found, setFound] = useState<DetectedSource[] | null>(null);
  const [closed, setClosed] = useState(false);
  const started = useRef(false);
  const offered = (settings as ImportSettings).importOffered;
  // Ngoài app (xem trước giao diện) chỉ chạy khi thêm ?import=auto vào địa chỉ.
  const enabled = inTauri || (typeof window !== "undefined" && new URLSearchParams(window.location.search).get("import") === "auto");
  const ready = enabled && !offered && !whatsNew && !updating && view !== "accounts";

  useEffect(() => {
    if (!ready || started.current) return;
    started.current = true;
    importApi
      .detect()
      .then((r) => r.some((x) => x.instances.length > 0) && setFound(r))
      .catch(() => {});
  }, [ready]);

  if (!ready || !found || closed) return null;
  return <ImportModal auto initial={found} onClose={() => setClosed(true)} />;
}
