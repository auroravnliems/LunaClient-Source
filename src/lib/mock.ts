// Dữ liệu mẫu để xem giao diện trong trình duyệt thường (ngoài Tauri), ví dụ:
//   http://localhost:3000/?view=instances&mode=cute
// Chỉ dùng khi thiết kế giao diện; trong app thật không bao giờ chạy tới đây.
import type { Account, Bootstrap, Instance, InstalledItem, ProjectHit } from "./api";

const now = Date.now();
const iso = (msAgo: number) => new Date(now - msAgo).toISOString();

const instances: Instance[] = [
  {
    id: "fabric-1-21-11-a1b2c3",
    name: "Sinh tồn cùng bạn bè",
    gameVersion: "1.21.11",
    loader: "fabric",
    loaderVersion: "0.19.5",
    versionId: "fabric-loader-0.19.5-1.21.11",
    createdAt: iso(86400e3 * 6),
    lastPlayed: iso(3600e3 * 2),
    playTimeSecs: 3600 * 14 + 1200,
    memoryMb: 6144,
    javaPath: null,
    jvmArgs: null,
    presetsInstalled: true,
    modpack: null,
    fo: null,
    horizonOlderServers: false,
  },
  {
    id: "neoforge-1-21-1-d4e5f6",
    name: "Modpack kỹ thuật",
    gameVersion: "1.21.1",
    loader: "neoforge",
    loaderVersion: "21.1.264",
    versionId: "neoforge-21.1.264",
    createdAt: iso(86400e3 * 20),
    lastPlayed: iso(86400e3 * 3),
    playTimeSecs: 3600 * 52,
    memoryMb: null,
    javaPath: null,
    jvmArgs: null,
    presetsInstalled: true,
    modpack: null,
    fo: null,
    horizonOlderServers: false,
  },
  {
    id: "minecraft-26-3-778899",
    name: "Minecraft 26.3",
    gameVersion: "26.3",
    loader: "vanilla",
    loaderVersion: null,
    versionId: null,
    createdAt: iso(86400e3),
    lastPlayed: null,
    playTimeSecs: 0,
    memoryMb: null,
    javaPath: null,
    jvmArgs: null,
    presetsInstalled: false,
    modpack: null,
    fo: null,
    horizonOlderServers: false,
  },
  {
    id: "horizon-26-3-aa11bb",
    name: "Horizon 26.3",
    gameVersion: "26.3",
    loader: "horizon",
    loaderVersion: null,
    versionId: null,
    createdAt: iso(3600e3 * 5),
    lastPlayed: null,
    playTimeSecs: 0,
    memoryMb: null,
    javaPath: null,
    jvmArgs: null,
    presetsInstalled: false,
    modpack: null,
    fo: null,
    horizonOlderServers: false,
  },
];

const accounts: Account[] = [
  { id: "c5a1ed3367a83411bd0e04520683d321", name: "Luna_2026", kind: "offline", skinModel: "slim", skinUrl: null, selected: true },
  { id: "b50ad385829d3141a2167e7d7539ba7f", name: "SteveVN", kind: "microsoft", skinModel: "classic", skinUrl: null, selected: false },
];

function bootstrap(): Bootstrap {
  const params = new URLSearchParams(window.location.search);
  return {
    brands: [
      { id: "luna", name: "LunaClient", tagline: "Nhẹ nhàng, mượt mà, sẵn sàng vào server.", accent: "#8b7cff", accent2: "#c4b5ff" },
      { id: "tachyon", name: "TachyonClient", tagline: "Nhanh hơn ánh sáng.", accent: "#38c8ff", accent2: "#9be7ff" },
    ],
    servers: [
      { name: "Luna Network", address: "lunanw.online", description: "PC & PE · 1.21.11 – 26.x", featured: true },
    ],
    news: [
      {
        title: "Chào mừng đến với launcher mới!",
        date: "2026-10-21",
        body: "Tạo phiên bản ở tab Tạo phiên bản, thêm tài khoản ở thanh dưới rồi bấm Chơi.",
        link: null,
      },
    ],
    recommendedVersion: "1.21.11",
    ingameVersions: ["1.21.11"],
    settings: {
      brand: params.get("brand") ?? "luna",
      uiMode: (["simple", "synth80", "cute"] as const).find((m) => m === params.get("mode")) ?? "synth80",
      language: "vi",
      memoryMb: 4096,
      javaPath: null,
      jvmArgs: "",
      gameWidth: null,
      gameHeight: null,
      hideOnLaunch: true,
      curseforgeKey: null,
      selectedInstance: instances[0].id,
      scanMods: true,
      modGuard: true,
      autoUpdate: true,
      discordPresence: true,
      firstRunDone: true,
      lastSeenVersion: "0.5.0",
      heroArt: params.get("bg") ?? "bg_18_moon_gate",
      moon: "",
      reduceMotion: false,
      uiLite: false,
      uiLiteOffered: false,
      themeShade: params.get("shade") === "light" ? "light" : "dark",
      importOffered: true,
    },
    accounts,
    instances,
    offlineAllowed: true,
    microsoftConfigured: false,
    discordReadyBrands: [],
    curseforgeConfigured: false,
    version: "0.5.0",
    dataDir: "C:\\Users\\ban\\AppData\\Roaming\\LunaClient",
  };
}

const hits: ProjectHit[] = ["Sodium", "Lithium", "Iris Shaders", "Mod Menu", "Entity Culling"].map((title, i) => ({
  source: "modrinth",
  id: `p${i}`,
  slug: title.toLowerCase().replace(/\s/g, "-"),
  title,
  description: "Mod tối ưu hiệu năng phổ biến, tương thích tốt với các mod khác.",
  author: "tác giả",
  iconUrl: null,
  downloads: 1_000_000 * (9 - i),
  categories: ["optimization", "fabric"],
  pageUrl: "",
}));

const installed: InstalledItem[] = ["Sodium", "Lithium", "Fabric API"].map((title, i) => ({
  filename: `${title.toLowerCase().replace(/\s/g, "-")}-1.0.${i}.jar`,
  enabled: i !== 2,
  size: 1_200_000 + i * 300_000,
  meta: { source: "modrinth", projectId: `p${i}`, title, version: `1.0.${i}`, iconUrl: null },
}));

/** Mod mẫu của instance Horizon: đủ các loại để soát giao diện. */
const horizonInstalled: InstalledItem[] = [
  { filename: "ruby_ores-1.2.hmod", enabled: true, size: 84_000, meta: null,
    horizon: { id: "ruby_ores", name: "Ruby Ores", version: "1.2", kind: "content", folder: "horizon-mods", pin: null, problem: null } },
  { filename: "hud_tweaks.hmod", enabled: false, size: 412_000, meta: null,
    horizon: { id: "hud_tweaks", name: "HUD Tweaks", version: "0.3.0", kind: "wasm", folder: "horizon-mods", pin: null, problem: null } },
  { filename: "zoom.hmod", enabled: true, size: 23_000, meta: null,
    horizon: { id: "zoom", name: "Zoom", version: "0.1.0", kind: "native", folder: "horizon-native-mods", pin: "0b14f8acfd97fa2c750e42795249dcc981178ca4",
      problem: "Mod native (mã Rust): phải biên dịch vào game mới chạy — launcher chưa hỗ trợ biên dịch, mod này hiện CHƯA chạy trong game." } },
  { filename: "sodium_horizon-0.4.0.hnmod", enabled: false, size: 61_318, meta: null,
    horizon: { id: "sodium_horizon", name: "sodium_horizon", version: "0.4.0", kind: "legacy", folder: "horizon-mods", pin: null,
      problem: "Định dạng cũ (.hnmod) — Horizon đã bỏ, không chạy được ở bất kỳ launcher nào. Hãy tải bản .hmod mới của mod (nhờ tác giả đăng lại)." } },
];

export async function mockInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (cmd === "list_installed" && String(args?.instanceId ?? "").startsWith("horizon") && args?.kind === "mod")
    return horizonInstalled as T;
  const table: Record<string, unknown> = {
    bootstrap: bootstrap(),
    list_instances: instances,
    horizon_status: { installed: false, version: null, title: null, minecraft: "26.3", validated: false, notice: "Horizon là phần mềm LGPL-3.0, không liên kết với Mojang hay Microsoft (mẫu xem trước)." },
    curseforge_available: false,
    fo_releases: [
      { gameVersion: "26.3", versionId: "a", versionNumber: "15.0.0-beta.2", versionType: "beta" },
      { gameVersion: "26.2", versionId: "b", versionNumber: "14.1.1", versionType: "release" },
      { gameVersion: "1.21.11", versionId: "c", versionNumber: "12.3.0", versionType: "release" },
      { gameVersion: "1.21.1", versionId: "d", versionNumber: "6.5.0", versionType: "release" },
    ],
    fetch_news: {
      releases: [
        {
          version: "0.2.0",
          date: "2026-10-22",
          title: "Thông báo cập nhật và tin tức tự động",
          items: ["Có bản mới là launcher báo ngay.", "Tab Tin tức hiện ghi chú của từng bản cập nhật."],
        },
        {
          version: "0.1.9",
          date: "2026-10-22",
          title: "Gói Luna Tối ưu, tính năng PvP và chống hack",
          items: ["Gói cài sẵn Luna Tối ưu.", "10 tính năng PvP trong menu Right Shift."],
        },
      ],
      announcements: [
        {
          title: "Chào mừng đến với launcher mới!",
          date: "2026-10-20",
          body: "Tạo phiên bản ở tab Tạo phiên bản, thêm tài khoản ở thanh dưới rồi bấm Chơi.",
          link: null,
        },
      ],
    },
    list_accounts: accounts,
    // Tủ đồ: ảnh xem trước lấy từ public (chỉ xem thử giao diện); ?luna=in = đã đăng nhập.
    cosmetics_view: {
      catalog: [
        { id: "moon", name: "Crystal Moon", kind: "cape", access: "free", version: 1, size: 0, animated: false, previewUrl: "/logo-cute.png" },
        { id: "aurora", name: "Aurora", kind: "cape", access: "free", version: 1, size: 0, animated: false, previewUrl: "/logo-simple.png" },
        { id: "luna_eclipse", name: "Luna Eclipse", kind: "cape", access: "plus", version: 1, size: 0, animated: true, previewUrl: "/logo-cute.png" },
        { id: "neon_horizon", name: "Neon Horizon", kind: "cape", access: "plus", version: 1, size: 0, animated: true, previewUrl: "/logo-simple.png" },
      ],
      wardrobe:
        new URLSearchParams(window.location.search).get("luna") === "in"
          ? { owned: ["moon", "aurora", "luna_eclipse"], equipped: { cape: "luna_eclipse" } }
          : null,
    },
    // Tài khoản LunaClient: ?luna=in xem trạng thái đã đăng nhập (mặc định chưa đăng nhập).
    luna_account_state:
      new URLSearchParams(window.location.search).get("luna") === "in"
        ? {
            available: true,
            account: {
              id: 1,
              discordId: "1",
              name: "Luna_2026",
              avatarUrl: null,
              plus: true,
              plusUntil: null,
              links: [{ uuid: "b50ad385829d3141a2167e7d7539ba7f", name: "Luna_2026" }],
            },
            currentLinked: false,
            currentIsMicrosoft: true,
          }
        : { available: true, account: null, currentLinked: null, currentIsMicrosoft: false },
    list_versions: ["26.3", "26.2", "26.1.2", "1.21.11", "1.21.10", "1.21.1", "1.20.1"].map((id, i) => ({
      id,
      kind: "release",
      releaseTime: iso(86400e3 * 30 * (i + 1)),
    })),
    loader_versions: [
      { version: "0.19.5", stable: true },
      { version: "0.19.4", stable: true },
    ],
    search_content: { hits, total: hits.length },
    list_installed: installed,
    running_instances: [],
    ping_server: { online: 10, max: 2027, version: "VeloFlame 1.7.2-26.3", motd: "PC & PE · 1.21.11 – 26.x", favicon: null, latencyMs: 24 },
  };
  // Tủ đồ 3D: ?fixtures=<url> đọc gói đã giải sẵn (<url>/<id>.json, <url>/skin.json) — chỉ để thử giao diện.
  const fixtures = new URLSearchParams(window.location.search).get("fixtures");
  if (cmd === "preview_skin")
    return (fixtures
      ? await fetch(`${fixtures}/skin.json`).then((r) => r.json())
      : { url: null, slim: false, source: "none", name: "LunaTest" }) as T;
  if (cmd === "cosmetics_view" && fixtures)
    return (await fetch(`${fixtures}/catalog.json`).then((r) => r.json())) as T;
  if (cmd === "cosmetic_pack") {
    if (!fixtures) throw "Chế độ xem trước: thêm ?fixtures=<url> để xem gói thật.";
    return (await fetch(`${fixtures}/${String(args?.id)}.json`).then((r) => r.json())) as T;
  }
  if (cmd in table) return table[cmd] as T;
  throw `Chế độ xem trước: lệnh "${cmd}" không chạy ngoài app.`;
}
