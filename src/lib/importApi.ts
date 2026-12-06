// Lệnh "Mang mod + cài đặt từ launcher khác sang" (Rust: src-tauri/src/import_cmds.rs, lõi: crates/luna-core/src/import).
// Tách khỏi api.ts; khi chạy ngoài app Tauri (xem trước giao diện) dùng dữ liệu mẫu ngay trong file này.
import { invoke as tauriInvoke } from "@tauri-apps/api/core";
import { listen as tauriListen, type UnlistenFn } from "@tauri-apps/api/event";
import { inTauri, type Instance, type Loader, type Settings } from "./api";

/** `Settings` có thêm cờ đã hỏi (Rust: `import_offered`); chưa có trong `Settings` của api.ts. */
export type ImportSettings = Settings & { importOffered?: boolean };

export type VersionOrigin = "metadata" | "mods" | "unknown";

export interface ImportSettingsInfo {
  options: boolean;
  servers: boolean;
  config: boolean;
  resourcePacks: number;
  shaderPacks: number;
}

export interface DetectedInstance {
  id: string;
  name: string;
  gameVersion: string | null;
  versionOrigin: VersionOrigin;
  loader: Loader;
  modCount: number;
  disabledModCount: number;
  settings: ImportSettingsInfo;
  saveCount: number;
  /** Dung lượng mod + cài đặt (byte, không tính thế giới). */
  size: number;
  savesSize: number;
  note: string | null;
  /** Có lý do thì không mang sang được. */
  blocked: string | null;
}

export interface DetectedSource {
  id: string;
  name: string;
  instances: DetectedInstance[];
}

export interface ImportRequest {
  items: { id: string; name?: string | null; gameVersion?: string | null }[];
  copySaves: boolean;
}

export interface SkippedFile {
  file: string;
  reason: string;
}

export interface ImportedInstance {
  name: string;
  source: string;
  instance: Instance | null;
  modsCopied: number;
  settingsCopied: number;
  worldsCopied: number;
  skipped: SkippedFile[];
  /** Số mục bỏ qua nhưng không liệt kê hết. */
  skippedMore: number;
  notes: string[];
  error: string | null;
}

export interface ImportReport {
  instances: ImportedInstance[];
}

export interface ImportProgress {
  /** Instance thứ mấy (từ 1) trên tổng số. */
  index: number;
  total: number;
  name: string;
  stage: "instance" | "check" | "mods" | "settings" | "saves";
  done: number;
  of: number;
}

export function hasSettings(i: DetectedInstance): boolean {
  const s = i.settings;
  return s.options || s.servers || s.config || s.resourcePacks > 0 || s.shaderPacks > 0;
}

// ------------------------------------------------------------------ dữ liệu mẫu (chỉ khi xem trước ngoài app)

const mockSources: DetectedSource[] = [
  {
    id: "prism",
    name: "Prism Launcher",
    instances: [
      {
        id: "prism:1",
        name: "Sinh tồn 1.21",
        gameVersion: "1.21.4",
        versionOrigin: "metadata",
        loader: "fabric",
        modCount: 64,
        disabledModCount: 2,
        settings: { options: true, servers: true, config: true, resourcePacks: 3, shaderPacks: 1 },
        saveCount: 4,
        size: 182 * 1024 * 1024,
        savesSize: 1.4 * 1024 * 1024 * 1024,
        note: null,
        blocked: null,
      },
      {
        id: "prism:2",
        name: "Modpack lạ",
        gameVersion: null,
        versionOrigin: "unknown",
        loader: "fabric",
        modCount: 12,
        disabledModCount: 0,
        settings: { options: true, servers: false, config: true, resourcePacks: 0, shaderPacks: 0 },
        saveCount: 0,
        size: 31 * 1024 * 1024,
        savesSize: 0,
        note: null,
        blocked: null,
      },
    ],
  },
  {
    id: "minecraft",
    name: "Minecraft (.minecraft)",
    instances: [
      {
        id: "minecraft:1",
        name: "Minecraft",
        gameVersion: "1.20.1",
        versionOrigin: "mods",
        loader: "forge",
        modCount: 38,
        disabledModCount: 0,
        settings: { options: true, servers: true, config: true, resourcePacks: 6, shaderPacks: 3 },
        saveCount: 1,
        size: 96 * 1024 * 1024,
        savesSize: 210 * 1024 * 1024,
        note: null,
        blocked: null,
      },
      {
        id: "minecraft:2",
        name: "Chỉ có cài đặt",
        gameVersion: null,
        versionOrigin: "unknown",
        loader: "vanilla",
        modCount: 0,
        disabledModCount: 0,
        settings: { options: true, servers: true, config: false, resourcePacks: 1, shaderPacks: 0 },
        saveCount: 0,
        size: 4 * 1024 * 1024,
        savesSize: 0,
        note: null,
        blocked: null,
      },
      {
        id: "minecraft:3",
        name: "Mod không rõ loader",
        gameVersion: null,
        versionOrigin: "unknown",
        loader: "vanilla",
        modCount: 3,
        disabledModCount: 0,
        settings: { options: false, servers: false, config: false, resourcePacks: 0, shaderPacks: 0 },
        saveCount: 0,
        size: 2 * 1024 * 1024,
        savesSize: 0,
        note: null,
        blocked: "Không nhận ra loader (Fabric/Forge/NeoForge/Quilt) của các mod này",
      },
    ],
  },
];

const mockProgress = new Set<(p: ImportProgress) => void>();

async function mockRun(req: ImportRequest): Promise<ImportReport> {
  const all = mockSources.flatMap((s) => s.instances.map((i) => ({ s, i })));
  const picked = req.items.map((it) => ({ it, found: all.find((a) => a.i.id === it.id) })).filter((x) => x.found);
  const stages: ImportProgress["stage"][] = ["instance", "check", "mods", "settings"];
  for (const [n, { found }] of picked.entries()) {
    for (const stage of stages) {
      for (let d = 0; d <= 4; d++) {
        mockProgress.forEach((cb) =>
          cb({ index: n + 1, total: picked.length, name: found!.i.name, stage, done: d, of: 4 }),
        );
        await new Promise((r) => setTimeout(r, 120));
      }
    }
  }
  return {
    instances: picked.map(({ it, found }) => ({
      name: it.name ?? found!.i.name,
      source: found!.s.name,
      instance: null,
      modsCopied: found!.i.modCount,
      settingsCopied: 40,
      worldsCopied: req.copySaves ? found!.i.saveCount : 0,
      skipped: found!.i.modCount > 20 ? [{ file: "meteor-client.jar", reason: "launcher chặn mod gian lận: mod gian lận \"meteor-client\"" }] : [],
      skippedMore: 0,
      notes: ["Bản loader sẽ được chọn (mới nhất hợp với Minecraft) ở lần chơi đầu"],
      error: null,
    })),
  };
}

export const importApi = {
  detect: (): Promise<DetectedSource[]> =>
    inTauri ? tauriInvoke<DetectedSource[]>("import_detect") : new Promise((r) => setTimeout(() => r(mockSources), 400)),
  run: (req: ImportRequest): Promise<ImportReport> =>
    inTauri ? tauriInvoke<ImportReport>("import_run", { req }) : mockRun(req),
  progress: (cb: (p: ImportProgress) => void): Promise<UnlistenFn> => {
    if (inTauri) return tauriListen<ImportProgress>("import-progress", (e) => cb(e.payload));
    mockProgress.add(cb);
    return Promise.resolve(() => void mockProgress.delete(cb));
  },
};
