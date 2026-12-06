"use client";

import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import {
  api,
  errorText,
  events,
  inTauri,
  type Account,
  type Bootstrap,
  type Brand,
  type Instance,
  type LogEvent,
  type News,
  type ReleaseNote,
  type Settings,
  type UiMode,
} from "./api";
import type { Update } from "@tauri-apps/plugin-updater";

export type View =
  "appearance" | "wardrobe" | "home" | "create" | "instances" | "mods" | "resourcepacks" | "shaders" | "servers" | "accounts" | "settings";

export interface LaunchInfo {
  phase: "idle" | "preparing" | "running" | "error";
  stage?: string;
  done?: number;
  total?: number;
  message?: string | null;
  /** Dòng chi tiết của bước đang chạy (Horizon: log của preparer). */
  detail?: string | null;
}

/** Tiến độ tự cập nhật launcher (byte đã tải / tổng; `installing` = đang chạy bộ cài). */
export interface UpdateProgress {
  version: string;
  done: number;
  total: number;
  installing?: boolean;
}

export type ToastKind = "info" | "success" | "warning" | "error";

export interface Toast {
  id: number;
  kind: ToastKind;
  text: string;
  action?: { label: string; run: () => void };
  /** Nút thứ hai (vd. "Mở thư mục crash"). */
  action2?: { label: string; run: () => void };
  /** Thời gian tự tắt (ms) — giao diện vẽ vạch đếm ngược; không có = thông báo dính, chờ người dùng đóng. */
  ttl?: number;
}

/** Bản launcher mới đang chờ cài (thấy lúc launcher đang mở). */
export interface AvailableUpdate {
  version: string;
  /** Ghi chú phát hành: dòng đầu là tiêu đề, các dòng sau là từng mục. */
  notes: string;
  update: Update;
}

interface Store {
  boot: Bootstrap;
  settings: Settings;
  brand: Brand;
  accounts: Account[];
  account: Account | null;
  instances: Instance[];
  selected: Instance | null;
  view: View;
  setView: (v: View) => void;
  launches: Record<string, LaunchInfo>;
  logs: Record<string, LogEvent[]>;
  toasts: Toast[];
  toast: (
    kind: ToastKind,
    text: string,
    action?: Toast["action"],
    opts?: { sticky?: boolean; action2?: Toast["action2"] },
  ) => void;
  dismiss: (id: number) => void;
  updateSettings: (patch: Partial<Settings>) => Promise<void>;
  refreshInstances: () => Promise<void>;
  refreshAccounts: () => Promise<void>;
  selectInstance: (id: string) => Promise<void>;
  play: (instanceId: string, server?: string) => Promise<void>;
  stop: (instanceId: string) => Promise<void>;
  consoleFor: string | null;
  setConsoleFor: (id: string | null) => void;
  updating: UpdateProgress | null;
  installUpdate: (update: Update) => Promise<void>;
  /** Tin tức + ghi chú phát hành từ máy chủ (null = đang tải). */
  news: News | null;
  availableUpdate: AvailableUpdate | null;
  /** Ghi chú của bản vừa cập nhật, hiện một lần ("Có gì mới"). */
  whatsNew: ReleaseNote | null;
  closeWhatsNew: () => void;
  /** Chế độ giao diện đang hiện. */
  mode: UiMode;
}

const StoreContext = createContext<Store | null>(null);

const MAX_LOG_LINES = 3000;
/** Launcher đang mở thì 15 phút kiểm tra bản mới một lần (latest.json rất nhẹ). */
const UPDATE_RECHECK_MS = 15 * 60 * 1000;

/** Dòng đầu ghi chú phát hành = tiêu đề bản cập nhật. */
function notesTitle(notes: string): string {
  return (notes.split("\n")[0] ?? "").trim();
}

export function useStore(): Store {
  const s = useContext(StoreContext);
  if (!s) throw new Error("useStore phải nằm trong <StoreProvider>");
  return s;
}

export function StoreProvider({ children, fallback }: { children: ReactNode; fallback: (error: string | null) => ReactNode }) {
  const [boot, setBoot] = useState<Bootstrap | null>(null);
  const [bootError, setBootError] = useState<string | null>(null);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [accounts, setAccounts] = useState<Account[]>([]);
  const [instances, setInstances] = useState<Instance[]>([]);
  // Xem trước ngoài app: ?view=instances chọn tab mở sẵn.
  const [view, setView] = useState<View>(() =>
    inTauri ? "home" : ((new URLSearchParams(window.location.search).get("view") as View | null) ?? "home"),
  );
  const [launches, setLaunches] = useState<Record<string, LaunchInfo>>({});
  const [logs, setLogs] = useState<Record<string, LogEvent[]>>({});
  const logBuf = useRef<Record<string, LogEvent[]>>({});
  const logFlush = useRef(0);
  const [toasts, setToasts] = useState<Toast[]>([]);
  const [consoleFor, setConsoleFor] = useState<string | null>(null);
  const toastId = useRef(0);
  const reportedErrors = useRef(new Set<string>());
  const settingsRef = useRef<Settings | null>(null);
  settingsRef.current = settings;
  const launchesRef = useRef(launches);
  launchesRef.current = launches;
  const [updating, setUpdating] = useState<UpdateProgress | null>(null);
  const [news, setNews] = useState<News | null>(null);
  const [availableUpdate, setAvailableUpdate] = useState<AvailableUpdate | null>(null);
  const [whatsNew, setWhatsNew] = useState<ReleaseNote | null>(null);
  const notifiedVersion = useRef<string | null>(null);
  const whatsNewChecked = useRef(false);
  const themeAnimTimer = useRef(0);

  const dismiss = useCallback((id: number) => setToasts((t) => t.filter((x) => x.id !== id)), []);
  const toast = useCallback(
    (kind: ToastKind, text: string, action?: Toast["action"], opts?: { sticky?: boolean; action2?: Toast["action2"] }) => {
      const id = ++toastId.current;
      const ttl = opts?.sticky ? undefined : kind === "error" ? 9000 : 5000;
      setToasts((t) => [...t.slice(-4), { id, kind, text, action, action2: opts?.action2, ttl }]);
      if (ttl) window.setTimeout(() => dismiss(id), ttl);
    },
    [dismiss],
  );

  useEffect(() => {
    api
      .bootstrap()
      .then((b) => {
        setBoot(b);
        setSettings(b.settings);
        setAccounts(b.accounts);
        setInstances(b.instances);
        if (!b.accounts.length) setView("accounts");
      })
      .catch((e) => setBootError(errorText(e)));
  }, []);

  // Sự kiện từ Rust: tiến độ tải, trạng thái game, log.
  useEffect(() => {
    const subs = [
      events.progress((p) =>
        setLaunches((l) => ({
          ...l,
          [p.instanceId]: {
            phase: "preparing",
            stage: p.stage,
            done: p.done,
            total: p.total,
            detail: p.detail ?? null,
          },
        })),
      ),
      events.state((s) => {
        setLaunches((l) => ({
          ...l,
          [s.instanceId]: {
            phase: s.state === "exited" ? "idle" : s.state,
            message: s.message,
          },
        }));
        if (s.state === "error" && s.message) {
          reportedErrors.current.add(s.message);
          toast("error", s.message);
        }
        if (s.state === "running") setLogs((l) => ({ ...l, [s.instanceId]: [] }));
        if (s.state === "exited") {
          api
            .listInstances()
            .then(setInstances)
            .catch(() => {});
          if (s.exitCode !== null && s.exitCode !== 0) {
            // Rust có thể gửi kèm lý do (vd. Horizon báo lỗi rõ ràng); không có thì báo mã thoát.
            toast(
              "error",
              s.message ?? `Game đã tắt bất thường (mã ${s.exitCode}).`,
              { label: "Xem log", run: () => setConsoleFor(s.instanceId) },
              {
                sticky: true,
                action2: {
                  label: "Mở thư mục crash",
                  run: () => void api.openInstanceFolder(s.instanceId, "crash-reports").catch(() => {}),
                },
              },
            );
          }
        }
      }),
      // Game in hàng nghìn dòng lúc khởi động: cập nhật từng dòng = vẽ lại cả launcher + chép mảng 3000 dòng mỗi lần
      // (launcher giật, tranh CPU với game). Gom vào bộ đệm, đổ ra state tối đa ~6 lần/giây.
      events.log((e) => {
        const buf = logBuf.current;
        (buf[e.instanceId] ??= []).push(e);
        if (logFlush.current) return;
        logFlush.current = window.setTimeout(() => {
          logFlush.current = 0;
          const pending = logBuf.current;
          logBuf.current = {};
          setLogs((l) => {
            const out = { ...l };
            for (const [id, lines] of Object.entries(pending)) {
              const merged = (l[id] ?? []).concat(lines);
              out[id] = merged.length > MAX_LOG_LINES ? merged.slice(-(MAX_LOG_LINES - 500)) : merged;
            }
            return out;
          });
        }, 160);
      }),
      events.anticheat((e) => {
        const names = e.hits.map((h) => h.file).join(", ");
        toast("warning", `Đã vô hiệu hoá ${e.hits.length} mod gian lận: ${names}. Game vẫn chạy bình thường không có chúng.`);
      }),
      events.modGuard((e) => {
        for (const h of e.hits) toast("warning", `Đã tắt mod ${h.file}: ${h.reason}. Bật lại được ở mục Mod.`);
      }),
      events.presetsDone((e) => {
        if (e.error) toast("warning", `Không cài được gói mặc định: ${e.error}`);
        else if (e.report) {
          const n = e.report.installed.length;
          toast("success", `Đã cài sẵn ${n} mục cho instance mới.`);
          if (e.report.blocked.length) toast("error", `Đã chặn ${e.report.blocked.length} file nguy hiểm.`);
        }
      }),
    ];
    return () => {
      subs.forEach((p) => p.then((un) => un()));
      window.clearTimeout(logFlush.current);
      logFlush.current = 0;
    };
  }, [toast]);

  const brand = useMemo(() => {
    if (!boot || !settings) return null;
    return boot.brands.find((b) => b.id === settings.brand) ?? boot.brands[0];
  }, [boot, settings]);

  const mode: UiMode = settings?.uiMode ?? "synth80";

  // Áp chủ đề: chế độ giao diện + màu thương hiệu.
  useEffect(() => {
    if (!settings || !brand) return;
    const root = document.documentElement;
    const shade = settings.themeShade === "light" ? "light" : "dark";
    // Đổi chủ đề / sáng tối: bật chuyển màu ~0,4 s cho mọi khối (globals.css html.theme-anim) để không nháy.
    if ((root.dataset.mode && root.dataset.mode !== mode) || (root.dataset.shade && root.dataset.shade !== shade)) {
      root.classList.add("theme-anim");
      window.clearTimeout(themeAnimTimer.current);
      themeAnimTimer.current = window.setTimeout(() => root.classList.remove("theme-anim"), 450);
    }
    root.dataset.mode = mode;
    root.dataset.shade = shade;
    root.dataset.brand = brand.id;
    root.dataset.reduce = String(!!settings.reduceMotion || !!settings.uiLite);
    root.dataset.lite = String(!!settings.uiLite);
    root.style.setProperty("--brand-accent", brand.accent);
    root.style.setProperty("--brand-accent-2", brand.accent2 || brand.accent);
    document.title = brand.name;
  }, [settings, brand, mode]);

  // Tải + cài bản cập nhật, hiện màn hình tiến độ; cài xong launcher tự mở lại.
  const installUpdate = useCallback(
    async (update: Update) => {
      setUpdating({ version: update.version, done: 0, total: 0 });
      try {
        await update.downloadAndInstall((e) => {
          if (e.event === "Started") setUpdating((u) => u && { ...u, total: e.data.contentLength ?? 0 });
          else if (e.event === "Progress") setUpdating((u) => u && { ...u, done: u.done + e.data.chunkLength });
          else setUpdating((u) => u && { ...u, done: u.total, installing: true });
        });
        const { relaunch } = await import("@tauri-apps/plugin-process");
        await relaunch();
      } catch (e) {
        setUpdating(null);
        toast("error", `Không cập nhật được: ${errorText(e)}`);
      }
    },
    [toast],
  );

  // Tự cập nhật: mở launcher có bản mới thì tải + cài luôn (chưa có game nào chạy nên không mất gì);
  // khi đang mở thì kiểm tra lại định kỳ và chỉ mời cập nhật — không tự khởi động lại giữa lúc đang chơi/đang tải.
  useEffect(() => {
    if (!inTauri || !boot || !boot.settings.autoUpdate) return;
    let cancelled = false;
    const probe = async (atStartup: boolean) => {
      try {
        const { check } = await import("@tauri-apps/plugin-updater");
        const update = await check();
        if (!update || cancelled) return;
        const busy = Object.values(launchesRef.current).some((l) => l.phase === "preparing" || l.phase === "running");
        if (atStartup && !busy) {
          await installUpdate(update);
          return;
        }
        const notes = update.body ?? "";
        setAvailableUpdate({ version: update.version, notes, update });
        // Mỗi bản chỉ báo một lần (lần kiểm tra sau vẫn thấy bản đó thì thôi).
        if (notifiedVersion.current === update.version) return;
        notifiedVersion.current = update.version;
        const title = notesTitle(notes);
        toast(
          "info",
          `Có bản mới ${update.version}${title ? `: ${title}` : ""}. Bản này sẽ tự cài lần mở launcher tới.`,
          { label: "Cập nhật ngay", run: () => void installUpdate(update) },
          { sticky: true },
        );
        if (Object.values(launchesRef.current).some((l) => l.phase === "running")) {
          void api.notifyIngameUpdate(update.version, title).catch(() => {});
        }
        api
          .fetchNews()
          .then(setNews)
          .catch(() => {});
      } catch {
        // Chưa có máy chủ cập nhật hoặc mất mạng: bỏ qua, không làm phiền người chơi.
      }
    };
    void probe(true);
    const timer = window.setInterval(() => void probe(false), UPDATE_RECHECK_MS);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [boot, toast, installUpdate]);

  const updateSettings = useCallback(
    async (patch: Partial<Settings>) => {
      const cur = settingsRef.current;
      if (!cur) return;
      const next = { ...cur, ...patch };
      setSettings(next);
      try {
        setSettings(await api.saveSettings(next));
      } catch (e) {
        setSettings(cur);
        toast("error", errorText(e));
      }
    },
    [toast],
  );

  // Đo tốc độ vẽ giao diện vài giây sau khi mở (một lần): máy yếu / WebView2 vẽ bằng CPU thì gợi ý "Giao diện nhẹ".
  // Bỏ qua khi cửa sổ đang ẩn (rAF bị trình duyệt giãn ra → đo sai).
  const settingsReady = !!settings;
  useEffect(() => {
    const cur = settingsRef.current;
    if (!settingsReady || !cur || cur.uiLite || cur.uiLiteOffered) return;
    let frame = 0;
    let last = 0;
    let slow = 0;
    let count = 0;
    const start = window.setTimeout(() => {
      const tick = (t: number) => {
        if (document.hidden) return;
        if (last) {
          count++;
          if (t - last > 40) slow++; // < 25 FPS
        }
        last = t;
        if (count < 150) frame = requestAnimationFrame(tick);
        else if (slow / count > 0.3) {
          void updateSettings({ uiLiteOffered: true });
          toast(
            "info",
            "Launcher đang vẽ khá chậm trên máy này. Bật Giao diện nhẹ để mượt hơn (đổi lại được ở tab Giao diện).",
            { label: "Bật giao diện nhẹ", run: () => void updateSettings({ uiLite: true, uiLiteOffered: true }) },
            { sticky: true },
          );
        }
      };
      frame = requestAnimationFrame(tick);
    }, 4000);
    return () => {
      window.clearTimeout(start);
      cancelAnimationFrame(frame);
    };
  }, [settingsReady, toast, updateSettings]);

  // Tin tức + ghi chú phát hành (máy chủ, có lưu đệm khi mất mạng).
  useEffect(() => {
    if (!boot) return;
    api
      .fetchNews()
      .then(setNews)
      .catch(() => setNews({ releases: [], announcements: boot.news }));
  }, [boot]);

  // Vừa cập nhật lên bản mới: cho xem "Có gì mới" một lần. Người mới cài (chưa có phiên bản nào) thì không làm phiền.
  useEffect(() => {
    if (!boot || !news || whatsNewChecked.current) return;
    whatsNewChecked.current = true;
    const last = boot.settings.lastSeenVersion;
    if (last === boot.version) return;
    const upgraded = last !== null || boot.instances.length > 0;
    const note = news.releases.find((r) => r.version === boot.version);
    if (upgraded && note) setWhatsNew(note);
    void updateSettings({ lastSeenVersion: boot.version });
  }, [boot, news, updateSettings]);

  const closeWhatsNew = useCallback(() => setWhatsNew(null), []);

  const refreshInstances = useCallback(async () => setInstances(await api.listInstances()), []);
  const refreshAccounts = useCallback(async () => setAccounts(await api.listAccounts()), []);
  const selectInstance = useCallback((id: string) => updateSettings({ selectedInstance: id }), [updateSettings]);

  const play = useCallback(
    async (instanceId: string, server?: string) => {
      setLaunches((l) => ({
        ...l,
        [instanceId]: {
          phase: "preparing",
          stage: "version",
          done: 0,
          total: 1,
        },
      }));
      try {
        await api.launch(instanceId, server);
      } catch (e) {
        const msg = errorText(e);
        setLaunches((l) => ({ ...l, [instanceId]: { phase: "idle" } }));
        // Phần lớn lỗi đã được báo qua sự kiện `launch-state` (có thể tới sau một nhịp);
        // lỗi kiểu "đang chạy rồi" thì không có sự kiện nên báo ở đây.
        window.setTimeout(() => {
          if (!reportedErrors.current.has(msg)) toast("error", msg);
          reportedErrors.current.delete(msg);
        }, 400);
      }
    },
    [toast],
  );

  const stop = useCallback(async (instanceId: string) => {
    await api.killInstance(instanceId);
  }, []);

  if (!boot || !settings || !brand) return <>{fallback(bootError)}</>;

  const selected = instances.find((i) => i.id === settings.selectedInstance) ?? instances[0] ?? null;
  const account = accounts.find((a) => a.selected) ?? null;

  return (
    <StoreContext.Provider
      value={{
        boot,
        settings,
        brand,
        accounts,
        account,
        instances,
        selected,
        view,
        setView,
        launches,
        logs,
        toasts,
        toast,
        dismiss,
        updateSettings,
        refreshInstances,
        refreshAccounts,
        selectInstance,
        play,
        stop,
        consoleFor,
        setConsoleFor,
        updating,
        installUpdate,
        news,
        availableUpdate,
        whatsNew,
        closeWhatsNew,
        mode,
      }}
    >
      {children}
    </StoreContext.Provider>
  );
}
