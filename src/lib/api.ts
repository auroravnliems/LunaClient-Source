// Kiểu dữ liệu khớp với serde (camelCase) bên Rust và các hàm gọi lệnh Tauri.
import { invoke as tauriInvoke } from "@tauri-apps/api/core";
import { listen as tauriListen, type EventCallback, type UnlistenFn } from "@tauri-apps/api/event";
import { mockInvoke } from "./mock";
import type { CosmeticPack } from "./mcmodel";

export type { CosmeticPack };

/** Đang chạy trong cửa sổ app Tauri (không phải trình duyệt xem trước). */
export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

const invoke = <T>(cmd: string, args?: Record<string, unknown>): Promise<T> =>
  inTauri ? tauriInvoke<T>(cmd, args) : mockInvoke<T>(cmd, args);

const listen = <T>(event: string, cb: EventCallback<T>): Promise<UnlistenFn> =>
  inTauri ? tauriListen<T>(event, cb) : Promise.resolve(() => {});

/** Chủ đề giao diện: simple (bảng màu ShunguangDecor), synth80 (Synth 80 Crystal), cute (kit hồng–cyan). */
export type UiMode = "simple" | "synth80" | "cute";
/** Sáng / tối của chủ đề đang chọn (Rust: ThemeShade, mặc định "dark"). */
export type ThemeShade = "dark" | "light";

/** Tài khoản LunaClient (tuỳ chọn, đăng nhập Discord) — Rust luna_core::luna_account. */
export interface LunaAccount {
  id: number;
  discordId: string;
  name: string;
  avatarUrl: string | null;
  plus: boolean;
  plusUntil: number | null;
  links: { uuid: string; name: string }[];
}
export interface LunaAccountState {
  available: boolean;
  account: LunaAccount | null;
  currentLinked: boolean | null;
  currentIsMicrosoft: boolean;
}
/** Tủ đồ cosmetics — Rust luna_core::cosmetics. */
export interface CosmeticItem {
  id: string;
  name: string;
  kind: "cape" | "head" | "back" | "shoulder" | string;
  access: "free" | "plus" | "grant" | string;
  version: number;
  size: number;
  animated: boolean;
  previewUrl: string;
}
export interface WardrobeView {
  catalog: CosmeticItem[];
  wardrobe: { owned: string[]; equipped: Record<string, string> } | null;
}
export type Loader = "vanilla" | "fabric" | "quilt" | "forge" | "neoforge" | "horizon";
export type SkinModel = "classic" | "slim";
export type Source = "modrinth" | "curseforge";
export type ContentKind = "mod" | "resourcepack" | "shader";

export interface Brand {
  id: string;
  name: string;
  tagline: string;
  accent: string;
  accent2: string;
}

export interface PresetServer {
  name: string;
  address: string;
  description: string;
  featured: boolean;
}

export interface Settings {
  brand: string;
  uiMode: UiMode;
  language: string;
  memoryMb: number;
  javaPath: string | null;
  jvmArgs: string;
  gameWidth: number | null;
  gameHeight: number | null;
  hideOnLaunch: boolean;
  curseforgeKey: string | null;
  selectedInstance: string | null;
  scanMods: boolean;
  modGuard: boolean;
  autoUpdate: boolean;
  discordPresence: boolean;
  firstRunDone: boolean;
  /** Bản đã cho xem "Có gì mới". */
  lastSeenVersion: string | null;
  /** Nền banner trang chủ (public/ui/bg/<id>.webp). */
  heroArt: string;
  /** Logo mặt trăng: "" = theo chế độ giao diện. */
  moon: "" | "synth" | "crystal" | "cute_pink_cyan";
  reduceMotion: boolean;
  /** Giao diện nhẹ cho máy yếu: bỏ lớp trang trí, bóng đổ, animation (bật kèm giảm chuyển động). */
  uiLite: boolean;
  /** Đã gợi ý bật giao diện nhẹ (khi đo thấy launcher vẽ chậm) — chỉ hỏi một lần. */
  uiLiteOffered: boolean;
  themeShade: ThemeShade;
  importOffered: boolean;
}

/** Skin để mặc thử trong Tủ đồ (`preview_skin`): bản quyền = skin thật, offline = skin mặc định game chọn. */
export interface PreviewSkin {
  url: string | null;
  slim: boolean;
  source: "account" | "default" | "none";
  name: string;
}

export interface Account {
  id: string;
  name: string;
  kind: "offline" | "microsoft";
  skinModel: SkinModel;
  skinUrl: string | null;
  selected: boolean;
}

export interface Instance {
  id: string;
  name: string;
  gameVersion: string;
  loader: Loader;
  loaderVersion: string | null;
  versionId: string | null;
  createdAt: string;
  lastPlayed: string | null;
  playTimeSecs: number;
  memoryMb: number | null;
  javaPath: string | null;
  jvmArgs: string | null;
  presetsInstalled: boolean;
  /** Gói sẽ cài ở lần chơi đầu (`"fo"` = Fabulously Optimized). */
  modpack: string | null;
  /** Fabulously Optimized đang cài (tự lên bản mới mỗi lần chơi). */
  fo: { versionId: string; versionNumber: string } | null;
  /** Chỉ instance Horizon: bật chế độ thử nghiệm vào server cũ hơn 26.3 (mặc định tắt). */
  horizonOlderServers: boolean;
}

/** Trạng thái Horizon (game Rust): bản build đã cài (nếu có), bản Minecraft và ghi chú giấy phép. */
export interface HorizonStatus {
  installed: boolean;
  version: string | null;
  title: string | null;
  /** Bản Minecraft Horizon dùng (mặc định 26.3 khi chưa cài bản build nào). */
  minecraft: string;
  /** Bản build đã chạy được ít nhất một lần. */
  validated: boolean;
  /** Ghi chú LGPL-3.0 / không liên kết Mojang — hiện ở nơi giới thiệu Horizon. */
  notice: string;
}

export interface ReleaseNote {
  version: string;
  date: string;
  title: string;
  items: string[];
}

export interface News {
  releases: ReleaseNote[];
  announcements: NewsItem[];
}

/** Bản Fabulously Optimized mới nhất cho một bản Minecraft. */
export interface FoRelease {
  gameVersion: string;
  versionId: string;
  versionNumber: string;
  versionType: "release" | "beta" | "alpha";
}

export interface NewsItem {
  title: string;
  date: string;
  body: string;
  link: string | null;
}

export interface Bootstrap {
  brands: Brand[];
  servers: PresetServer[];
  news: NewsItem[];
  recommendedVersion: string;
  /** Bản game (Fabric) có mod giao diện LunaClient trong game. */
  ingameVersions: string[];
  settings: Settings;
  accounts: Account[];
  instances: Instance[];
  offlineAllowed: boolean;
  microsoftConfigured: boolean;
  curseforgeConfigured: boolean;
  /** Thương hiệu đã có Discord Application ID. */
  discordReadyBrands: string[];
  version: string;
  dataDir: string;
}

export interface GameVersion {
  id: string;
  kind: string;
  releaseTime: string;
}

export interface LoaderVersion {
  version: string;
  stable: boolean;
}

export interface DeviceCode {
  userCode: string;
  verificationUri: string;
  /** Trang đăng nhập đã điền sẵn mã. */
  loginUrl: string;
  /** Mã QR (SVG) của `loginUrl`. */
  qrSvg: string;
  expiresIn: number;
  interval: number;
}

export interface ProjectHit {
  source: Source;
  id: string;
  slug: string;
  title: string;
  description: string;
  author: string;
  iconUrl: string | null;
  downloads: number;
  categories: string[];
  pageUrl: string;
}

export interface SearchResult {
  hits: ProjectHit[];
  total: number;
}

export interface ContentMeta {
  source: Source;
  projectId: string;
  title: string;
  version: string;
  iconUrl: string | null;
}

/** Mod của instance Horizon (khác hẳn mod Java): loại, id, vì sao không chạy. */
export type HorizonModKind = "content" | "wasm" | "native" | "legacy" | "invalid";
export interface HorizonMod {
  id: string;
  name: string;
  version: string;
  kind: HorizonModKind;
  folder: string;
  pin: string | null;
  problem: string | null;
}

export interface InstalledItem {
  filename: string;
  enabled: boolean;
  size: number;
  meta: ContentMeta | null;
  horizon?: HorizonMod;
}

export type Severity = "info" | "low" | "medium" | "high" | "critical";
export type Verdict = "safe" | "suspicious" | "dangerous";

export interface ScanReport {
  file: string;
  verdict: Verdict;
  findings: { severity: Severity; title: string; location: string }[];
  verifiedSource: string | null;
}

export interface InstallReport {
  installed: string[];
  blocked: ScanReport[];
  warnings: ScanReport[];
  errors: string[];
}

export interface ServerStatus {
  online: number;
  max: number;
  version: string;
  motd: string;
  favicon: string | null;
  latencyMs: number;
}

export interface ProgressEvent {
  instanceId: string;
  stage: string;
  done: number;
  total: number;
  /** Dòng chi tiết (vd. log tiếng Anh của bước chuẩn bị Horizon) — hiện dưới thanh tiến độ. */
  detail?: string | null;
}

export interface StateEvent {
  instanceId: string;
  state: "preparing" | "running" | "exited" | "error";
  message: string | null;
  exitCode: number | null;
}

export interface LogEvent {
  instanceId: string;
  line: string;
  error: boolean;
}

export interface AntiCheatEvent {
  instanceId: string;
  hits: { file: string; reason: string }[];
}

export interface ModGuardEvent {
  instanceId: string;
  hits: { file: string; modId: string; reason: string }[];
}

export interface PresetsDoneEvent {
  instanceId: string;
  report: InstallReport | null;
  error: string | null;
}

export const api = {
  bootstrap: () => invoke<Bootstrap>("bootstrap"),
  saveSettings: (settings: Settings) => invoke<Settings>("save_settings", { settings }),
  listVersions: (includeSnapshots: boolean) => invoke<GameVersion[]>("list_versions", { includeSnapshots }),
  loaderVersions: (loader: Loader, game: string) => invoke<LoaderVersion[]>("loader_versions", { loader, game }),

  listInstances: () => invoke<Instance[]>("list_instances"),
  horizonStatus: () => invoke<HorizonStatus>("horizon_status"),
  curseforgeAvailable: () => invoke<boolean>("curseforge_available"),
  fetchNews: () => invoke<News>("fetch_news"),
  foReleases: () => invoke<FoRelease[]>("fo_releases"),
  notifyIngameUpdate: (version: string, title: string) => invoke<void>("notify_ingame_update", { version, title }),
  createInstance: (req: {
    name: string;
    gameVersion: string;
    loader: Loader;
    loaderVersion: string | null;
    installPresets: boolean;
    modpack?: string | null;
  }) => invoke<Instance>("create_instance", { req }),
  updateInstance: (patch: {
    id: string;
    name?: string;
    memoryMb?: number | null;
    javaPath?: string | null;
    jvmArgs?: string | null;
    horizonOlderServers?: boolean;
  }) => invoke<Instance>("update_instance", { patch }),
  deleteInstance: (id: string) => invoke<void>("delete_instance", { id }),
  openInstanceFolder: (id: string, sub?: string) => invoke<void>("open_instance_folder", { id, sub: sub ?? null }),
  openDataFolder: () => invoke<void>("open_data_folder"),

  listAccounts: () => invoke<Account[]>("list_accounts"),
  lunaAccountState: (refresh: boolean) => invoke<LunaAccountState>("luna_account_state", { refresh }),
  lunaAccountLogin: () => invoke<LunaAccount>("luna_account_login"),
  lunaAccountLoginCancel: () => invoke<void>("luna_account_login_cancel"),
  lunaAccountLogout: () => invoke<void>("luna_account_logout"),
  lunaAccountLink: () => invoke<LunaAccount>("luna_account_link"),
  lunaAccountUnlink: (uuid: string) => invoke<LunaAccount>("luna_account_unlink", { uuid }),
  cosmeticsView: () => invoke<WardrobeView>("cosmetics_view"),
  cosmeticsEquip: (slot: string, id: string | null) =>
    invoke<{ owned: string[]; equipped: Record<string, string> }>("cosmetics_equip", { slot, id }),
  cosmeticPack: (id: string, version: number) => invoke<CosmeticPack>("cosmetic_pack", { id, version }),
  previewSkin: () => invoke<PreviewSkin>("preview_skin"),
  addOfflineAccount: (name: string, model: SkinModel) => invoke<Account>("add_offline_account", { name, model }),
  microsoftBegin: () => invoke<DeviceCode>("microsoft_begin"),
  microsoftFinish: () => invoke<Account>("microsoft_finish"),
  microsoftCancel: () => invoke<void>("microsoft_cancel"),
  selectAccount: (id: string) => invoke<void>("select_account", { id }),
  removeAccount: (id: string) => invoke<void>("remove_account", { id }),
  setSkinModel: (id: string, model: SkinModel) => invoke<void>("set_skin_model", { id, model }),
  uploadSkin: (id: string, path: string, model: SkinModel) => invoke<void>("upload_skin", { id, path, model }),

  searchContent: (query: {
    source: Source;
    kind: ContentKind;
    query: string;
    instanceId: string;
    offset?: number;
    limit?: number;
    sort?: string;
  }) => invoke<SearchResult>("search_content", { query }),
  installContent: (instanceId: string, source: Source, kind: ContentKind, project: string) =>
    invoke<InstallReport>("install_content", { instanceId, source, kind, project }),
  importContent: (instanceId: string, kind: ContentKind, files: string[]) =>
    invoke<InstallReport>("import_content", { instanceId, kind, files }),
  listInstalled: (instanceId: string, kind: ContentKind) => invoke<InstalledItem[]>("list_installed", { instanceId, kind }),
  toggleContent: (instanceId: string, kind: ContentKind, filename: string, enabled: boolean) =>
    invoke<void>("toggle_content", { instanceId, kind, filename, enabled }),
  removeContent: (instanceId: string, kind: ContentKind, filename: string) =>
    invoke<void>("remove_content", { instanceId, kind, filename }),
  scanInstance: (instanceId: string) => invoke<ScanReport[]>("scan_instance", { instanceId }),
  pingServer: (address: string) => invoke<ServerStatus>("ping_server", { address }),

  launch: (instanceId: string, joinServer?: string) =>
    invoke<void>("launch", { instanceId, joinServer: joinServer ?? null }),
  killInstance: (instanceId: string) => invoke<void>("kill_instance", { instanceId }),
  runningInstances: () => invoke<string[]>("running_instances"),
};

export const events = {
  progress: (cb: (e: ProgressEvent) => void): Promise<UnlistenFn> => listen<ProgressEvent>("launch-progress", (e) => cb(e.payload)),
  state: (cb: (e: StateEvent) => void): Promise<UnlistenFn> => listen<StateEvent>("launch-state", (e) => cb(e.payload)),
  log: (cb: (e: LogEvent) => void): Promise<UnlistenFn> => listen<LogEvent>("game-log", (e) => cb(e.payload)),
  presetsDone: (cb: (e: PresetsDoneEvent) => void): Promise<UnlistenFn> =>
    listen<PresetsDoneEvent>("presets-done", (e) => cb(e.payload)),
  anticheat: (cb: (e: AntiCheatEvent) => void): Promise<UnlistenFn> =>
    listen<AntiCheatEvent>("anticheat", (e) => cb(e.payload)),
  modGuard: (cb: (e: ModGuardEvent) => void): Promise<UnlistenFn> =>
    listen<ModGuardEvent>("mod-guard", (e) => cb(e.payload)),
};

/** Lỗi từ Rust trả về dạng chuỗi; lỗi JS thì lấy message. */
export function errorText(e: unknown): string {
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message;
  return String(e);
}
