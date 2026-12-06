/**
 * Ảnh dùng trong launcher.
 * - Bộ asset Luna/Tachyon (chế độ Cute + nền banner + Aurora): public/ui, chép bằng scripts/copy-asset-kit.py --launcher-only.
 * - Bộ Synth 80 Crystal V2 (chế độ Simple: icon pha lê, logo, nền chân trời): public/synth, chép bằng scripts/copy-synth80.py.
 */
import type { UiMode } from "./api";

/** Nền chân trời Synth 80 — mặc định của chế độ Simple. */
export const SYNTH_HORIZON = "/synth/bg/horizon.webp";
export const SYNTH_HERO_ID = "synth_horizon";

/** 20 nền banner 3:1 của kit (trang chủ), chọn ở tab Giao diện. */
export const BACKGROUNDS: { id: string; label: string }[] = [
  { id: "bg_18_moon_gate", label: "Cổng trăng" },
  { id: "bg_13_candy_observatory", label: "Đài thiên văn kẹo" },
  { id: "bg_15_starlight_library", label: "Thư viện ánh sao" },
  { id: "bg_14_bunny_garden", label: "Vườn thỏ" },
  { id: "bg_08_aurora_canopy", label: "Tán cây cực quang" },
  { id: "bg_17_crystal_arch", label: "Cổng pha lê" },
  { id: "bg_01_ribbon_clouds", label: "Mây ruy băng" },
  { id: "bg_02_paper_orbit", label: "Quỹ đạo giấy" },
  { id: "bg_03_glass_bows", label: "Nơ thuỷ tinh" },
  { id: "bg_04_silk_heart", label: "Trái tim lụa" },
  { id: "bg_05_star_quilt", label: "Chăn sao" },
  { id: "bg_06_mochi_clouds", label: "Mây mochi" },
  { id: "bg_07_cherry_branch", label: "Cành anh đào" },
  { id: "bg_09_sugar_glass", label: "Kính đường" },
  { id: "bg_10_pearl_pond", label: "Hồ ngọc trai" },
  { id: "bg_11_cloud_cafe", label: "Quán mây" },
  { id: "bg_12_ribbon_bridge", label: "Cầu ruy băng" },
  { id: "bg_16_origami_flight", label: "Hạc giấy" },
  { id: "bg_19_pillow_fort", label: "Lâu đài gối" },
  { id: "bg_20_sakura_steps", label: "Bậc thềm anh đào" },
];

/** Giá trị mặc định của `settings.heroArt` bên Rust = "theo chế độ" (Simple: chân trời Synth, Cute: Cổng trăng). */
export const DEFAULT_BACKGROUND = "bg_18_moon_gate";

export function backgroundUrl(id: string | null | undefined): string {
  if (id === SYNTH_HERO_ID) return SYNTH_HORIZON;
  const known = BACKGROUNDS.some((b) => b.id === id) ? id : DEFAULT_BACKGROUND;
  return `/ui/bg/${known}.webp`;
}

/** Nền hero theo chế độ. */
export function heroUrl(mode: UiMode, heroArt: string): string {
  if (mode === "synth80" && (heroArt === DEFAULT_BACKGROUND || !heroArt)) return SYNTH_HORIZON;
  return backgroundUrl(heroArt);
}

export function heroLabel(mode: UiMode, heroArt: string): string {
  if (heroUrl(mode, heroArt) === SYNTH_HORIZON) return "Chân trời Synth 80";
  return BACKGROUNDS.find((b) => b.id === heroArt)?.label ?? "Chủ đề của bạn";
}

/** Aurora theo ngữ nghĩa của kit: chào, trống, không có kết quả, đang tải, thành công, lỗi thử lại được, đang chơi. */
export const AURORA = {
  wave: "/ui/art/mascot.webp",
  welcome: "/ui/art/chibi_46_welcome.webp",
  curious: "/ui/art/chibi_07_curious.webp",
  thinking: "/ui/art/chibi_06_thinking.webp",
  loading: "/ui/art/chibi_48_loading.webp",
  success: "/ui/art/chibi_18_thumbs_up.webp",
  worry: "/ui/art/chibi_29_worry.webp",
  gaming: "/ui/art/chibi_35_gaming.webp",
} as const;

/** Icon minh hoạ màu của kit (thẻ, hàng danh sách). */
export function icon(name: string): string {
  return `/ui/art/${name}.webp`;
}

/**
 * Icon theo vai trò, mỗi chủ đề một bộ: synth = pha lê Synth 80 (Synth 80), kit = icon minh hoạ kit (Cute),
 * glyph = glyph nét một màu của kit (Simple — phong cách ShunguangDecor, tô màu nhấn). Thêm khoá mới: nhớ thêm tên vào ICONS của copy-synth80.py / LAUNCHER_ICONS của copy-asset-kit.py.
 */
export const ICONS = {
  home: { synth: "ui_home", kit: "ui_02_home", glyph: "home" },
  instances: { synth: "ui_folder", kit: "ui_23_folder", glyph: "folder" },
  create: { synth: "ui_crafting", kit: "ui_64_crafting", glyph: "plus" },
  servers: { synth: "ui_servers", kit: "ui_04_servers", glyph: "server" },
  mods: { synth: "inventory_mod", kit: "ui_63_chest", glyph: "mods" },
  resourcepacks: { synth: "pack_organizer", kit: "ui_41_screenshot", glyph: "image" },
  shaders: { synth: "ui_sun", kit: "ui_32_sun", glyph: "sun" },
  appearance: { synth: "ui_shirt", kit: "ui_70_shirt", glyph: "shirt" },
  wardrobe: { synth: "ui_star", kit: "ui_69_cape", glyph: "cape" },
  accounts: { synth: "ui_profile", kit: "ui_07_profile", glyph: "profile" },
  settings: { synth: "ui_settings", kit: "ui_01_settings", glyph: "settings" },
  console: { synth: "ui_monitor", kit: "ui_42_monitor", glyph: "monitor" },
  folder: { synth: "memory", kit: "ui_23_folder", glyph: "folder" },
  refresh: { synth: "rewind", kit: "ui_14_refresh", glyph: "refresh" },
  theme: { synth: "custom_skies", kit: "ui_31_moon", glyph: "moon" },
  fps: { synth: "fps", kit: "ui_46_fps", glyph: "fps" },
  vanilla: { synth: "ui_pickaxe", kit: "ui_62_pickaxe", glyph: "pickaxe" },
  modded: { synth: "ui_crafting", kit: "ui_64_crafting", glyph: "grid" },
  game: { synth: "ui_gamepad", kit: "ui_43_gamepad", glyph: "gamepad" },
  java: { synth: "memory", kit: "ui_42_monitor", glyph: "bolt" },
  shield: { synth: "ui_shield", kit: "ui_27_shield", glyph: "shield" },
  discord: { synth: "ui_multiplayer", kit: "ui_08_friends", glyph: "friends" },
  star: { synth: "ui_star", kit: "ui_29_star", glyph: "star" },
} as const;

export type ArtName = keyof typeof ICONS;
export type ArtGlyph = (typeof ICONS)[ArtName]["glyph"];

/** URL icon minh hoạ theo vai trò + chế độ. */
export function artUrl(name: ArtName, mode: UiMode): string {
  const set = ICONS[name];
  if (mode === "synth80") return `/synth/icons/${set.synth}.webp`;
  return icon(set.kit);
}
