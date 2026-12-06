/**
 * Dựng mô hình người chơi + cosmetics bằng three.js, theo ĐÚNG toạ độ của game để xem trước trong Tủ đồ trông y như
 * trong game (mod Java: `cosmetic/LunaModel.java`, `cosmetic/ItemModel.java`, `cosmetic/CosmeticLayer.java`).
 *
 * Đơn vị là pixel (1/16 khối), không gian mô hình của game: trục Y hướng XUỐNG, mặt người chơi nhìn về −Z, gốc đầu và
 * thân ở cổ. `mcRoot()` lật (−1, −1, 1) và nâng 24 px như bộ vẽ thực thể của game → chân chạm y = 0, đầu hướng lên.
 */
import * as THREE from "three";

/** Lực "đẩy" mô hình (dùng cho ánh sáng): game dùng đèn hai hướng cố định. */
export function addLights(scene: THREE.Scene) {
  scene.add(new THREE.AmbientLight(0xffffff, 1.6));
  const key = new THREE.DirectionalLight(0xffffff, 1.5);
  key.position.set(-0.4, 1, -0.9);
  scene.add(key);
  const fill = new THREE.DirectionalLight(0xffffff, 0.5);
  fill.position.set(0.6, 0.4, 1);
  scene.add(fill);
}

export function pixelTexture(img: HTMLImageElement | HTMLCanvasElement): THREE.Texture {
  const t = new THREE.Texture(img);
  t.magFilter = THREE.NearestFilter;
  t.minFilter = THREE.NearestFilter;
  t.generateMipmaps = false;
  t.colorSpace = THREE.SRGBColorSpace;
  t.needsUpdate = true;
  return t;
}

export function loadImage(url: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.onload = () => resolve(img);
    img.onerror = () => reject(new Error("Không đọc được ảnh"));
    img.src = url;
  });
}

type V3 = [number, number, number];

/** Một tứ giác: 4 đỉnh (thứ tự vòng), UV (0–1, gốc trên-trái như ảnh), hướng ra ngoài để xếp mặt trước. */
interface Quad {
  p: V3[];
  uv: [number, number][];
  out: V3;
}

function quadsToGeometry(quads: Quad[]): THREE.BufferGeometry {
  const pos: number[] = [];
  const uv: number[] = [];
  const nrm: number[] = [];
  for (const q of quads) {
    const [a, b, c] = q.p;
    const e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    const e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let n: V3 = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
    const len = Math.hypot(n[0], n[1], n[2]);
    if (len < 1e-9) continue; // mặt dẹt (khối dày 0)
    n = [n[0] / len, n[1] / len, n[2] / len];
    // Xếp tam giác ngược chiều kim đồng hồ khi nhìn từ phía ngoài (mặt trước của three.js).
    const flip = n[0] * q.out[0] + n[1] * q.out[1] + n[2] * q.out[2] < 0;
    const order = flip ? [0, 2, 1, 0, 3, 2] : [0, 1, 2, 0, 2, 3];
    if (flip) n = [-n[0], -n[1], -n[2]];
    for (const i of order) {
      pos.push(...q.p[i]);
      // three.js: v = 0 ở đáy ảnh (flipY của Texture mặc định bật) → đảo v.
      uv.push(q.uv[i][0], 1 - q.uv[i][1]);
      nrm.push(...n);
    }
  }
  const g = new THREE.BufferGeometry();
  g.setAttribute("position", new THREE.Float32BufferAttribute(pos, 3));
  g.setAttribute("uv", new THREE.Float32BufferAttribute(uv, 2));
  g.setAttribute("normal", new THREE.Float32BufferAttribute(nrm, 3));
  return g;
}

/**
 * Khối Box UV y như `ModelPart.Cube` của game: (u, v) góc texture, gốc (x, y, z), cỡ (w, h, d), phồng `inflate`,
 * `mirror` lật trái/phải. `texW`×`texH` là cỡ texture theo đơn vị UV của mô hình (không phải cỡ ảnh thật).
 */
export function boxQuads(
  u: number, v: number,
  x: number, y: number, z: number,
  w: number, h: number, d: number,
  inflate: number, mirror: boolean,
  texW: number, texH: number,
): Quad[] {
  let x1 = x - inflate, y1 = y - inflate, z1 = z - inflate;
  let x2 = x + w + inflate;
  const y2 = y + h + inflate, z2 = z + d + inflate;
  if (mirror) [x1, x2] = [x2, x1];
  const v1: V3 = [x1, y1, z1], v2: V3 = [x2, y1, z1], v3: V3 = [x2, y2, z1], v4: V3 = [x1, y2, z1];
  const v5: V3 = [x1, y1, z2], v6: V3 = [x2, y1, z2], v7: V3 = [x2, y2, z2], v8: V3 = [x1, y2, z2];
  const j = u, k = u + d, l = u + d + w, m = u + d + w + w, n = u + d + w + d, o = u + d + w + d + w;
  const p = v, q = v + d, r = v + d + h;
  const cx = x + w / 2, cy = y + h / 2, cz = z + d / 2;
  const face = (verts: V3[], uu1: number, vv1: number, uu2: number, vv2: number): Quad => {
    // Polygon của game: đỉnh 0..3 nhận UV (u2,v1) (u1,v1) (u1,v2) (u2,v2).
    const uvs: [number, number][] = [
      [uu2 / texW, vv1 / texH], [uu1 / texW, vv1 / texH], [uu1 / texW, vv2 / texH], [uu2 / texW, vv2 / texH],
    ];
    const mx = verts.reduce((s, a) => s + a[0], 0) / 4, my = verts.reduce((s, a) => s + a[1], 0) / 4,
      mz = verts.reduce((s, a) => s + a[2], 0) / 4;
    return { p: verts, uv: uvs, out: [mx - cx, my - cy, mz - cz] };
  };
  return [
    face([v6, v5, v1, v2], k, p, l, q), // xuống (DOWN)
    face([v3, v4, v8, v7], l, q, m, p), // lên (UP)
    face([v1, v5, v8, v4], j, q, k, r), // tây (WEST)
    face([v2, v1, v4, v3], k, q, l, r), // bắc (NORTH) — mặt trước
    face([v6, v2, v3, v7], l, q, n, r), // đông (EAST)
    face([v5, v6, v7, v8], n, q, o, r), // nam (SOUTH)
  ];
}

export function mcRoot(): THREE.Group {
  const g = new THREE.Group();
  g.scale.set(-1, -1, 1);
  g.position.y = 24;
  return g;
}

/** Nhóm có gốc xoay (pivot) + góc xoay radian thứ tự ZYX như `ModelPart.translateAndRotate`. */
function part(pivot: V3, rot: V3 = [0, 0, 0]): THREE.Group {
  const g = new THREE.Group();
  g.position.set(...pivot);
  g.rotation.set(rot[0], rot[1], rot[2], "ZYX");
  return g;
}

// ------------------------------------------------------------------------------------------------ Người chơi

export interface PlayerParts {
  root: THREE.Group;
  head: THREE.Group;
  body: THREE.Group;
  rightArm: THREE.Group;
  leftArm: THREE.Group;
  rightLeg: THREE.Group;
  leftLeg: THREE.Group;
}

/**
 * Người chơi theo `PlayerModel` của game. `skin` = ảnh 64×64 (hoặc 64×32 kiểu cũ: tay/chân trái lật từ bên phải, không có
 * lớp ngoài trừ mũ). Không có skin → người mẫu một màu.
 */
export function buildPlayer(skin: HTMLImageElement | null, slim: boolean): { parts: PlayerParts; dispose: () => void } {
  const legacy = !!skin && skin.naturalHeight * 2 === skin.naturalWidth;
  const texH = legacy ? 32 : 64;
  const tex = skin ? pixelTexture(skin) : null;
  const inner = tex
    ? new THREE.MeshLambertMaterial({ map: tex, alphaTest: 0.5, side: THREE.FrontSide })
    : new THREE.MeshLambertMaterial({ color: 0x8a93a6 });
  const outer = tex ? new THREE.MeshLambertMaterial({ map: tex, alphaTest: 0.1, transparent: true, side: THREE.FrontSide }) : null;
  const geoms: THREE.BufferGeometry[] = [];
  const add = (g: THREE.Group, quads: Quad[], mat: THREE.Material) => {
    const geo = quadsToGeometry(quads);
    geoms.push(geo);
    g.add(new THREE.Mesh(geo, mat));
  };
  const box = (g: THREE.Group, u: number, v: number, o: V3, s: V3, inflate = 0, mirror = false, layer = false) => {
    if (layer && !outer) return;
    add(g, boxQuads(u, v, o[0], o[1], o[2], s[0], s[1], s[2], inflate, mirror, 64, texH), layer ? outer! : inner);
  };
  const root = mcRoot();
  const head = part([0, 0, 0]);
  box(head, 0, 0, [-4, -8, -4], [8, 8, 8]);
  box(head, 32, 0, [-4, -8, -4], [8, 8, 8], 0.5, false, true);
  const body = part([0, 0, 0]);
  box(body, 16, 16, [-4, 0, -2], [8, 12, 4]);
  if (!legacy) box(body, 16, 32, [-4, 0, -2], [8, 12, 4], 0.25, false, true);
  const aw = slim ? 3 : 4;
  const rightArm = part([-5, 2, 0]);
  box(rightArm, 40, 16, [slim ? -2 : -3, -2, -2], [aw, 12, 4]);
  if (!legacy) box(rightArm, 40, 32, [slim ? -2 : -3, -2, -2], [aw, 12, 4], 0.25, false, true);
  const leftArm = part([5, 2, 0]);
  if (legacy) box(leftArm, 40, 16, [-1, -2, -2], [aw, 12, 4], 0, true);
  else {
    box(leftArm, 32, 48, [-1, -2, -2], [aw, 12, 4]);
    box(leftArm, 48, 48, [-1, -2, -2], [aw, 12, 4], 0.25, false, true);
  }
  const rightLeg = part([-1.9, 12, 0]);
  box(rightLeg, 0, 16, [-2, 0, -2], [4, 12, 4]);
  if (!legacy) box(rightLeg, 0, 32, [-2, 0, -2], [4, 12, 4], 0.25, false, true);
  const leftLeg = part([1.9, 12, 0]);
  if (legacy) box(leftLeg, 0, 16, [-2, 0, -2], [4, 12, 4], 0, true);
  else {
    box(leftLeg, 16, 48, [-2, 0, -2], [4, 12, 4]);
    box(leftLeg, 0, 48, [-2, 0, -2], [4, 12, 4], 0.25, false, true);
  }
  root.add(head, body, rightArm, leftArm, rightLeg, leftLeg);
  return {
    parts: { root, head, body, rightArm, leftArm, rightLeg, leftLeg },
    dispose: () => {
      geoms.forEach((g) => g.dispose());
      inner.dispose();
      outer?.dispose();
      tex?.dispose();
    },
  };
}

/** Dáng đứng chờ như game (tay đung đưa nhẹ theo thời gian). */
export function idlePose(p: PlayerParts, t: number) {
  const sway = Math.sin(t * 0.067 * 20) * 0.05;
  const breathe = Math.cos(t * 0.09 * 20) * 0.05 + 0.05;
  p.rightArm.rotation.set(sway, 0, breathe, "ZYX");
  p.leftArm.rotation.set(-sway, 0, -breathe, "ZYX");
}

// ------------------------------------------------------------------------------------------------ Cosmetics

/** Gói đã giải (lệnh `cosmetic_pack`, `luna_core::cosmetic_preview`). */
export interface CosmeticPack {
  kind: string;
  meta: Record<string, unknown>;
  model: ModelJson | null;
  item: ItemJson | null;
  texture: string | null;
  frames: string[];
  fps: number;
}

interface ModelCube {
  origin: V3;
  size: V3;
  uv: [number, number];
  inflate?: number;
  mirror?: boolean;
}
interface ModelNode {
  pivot?: V3;
  rotation?: V3;
  cubes?: ModelCube[];
  children?: ModelNode[];
}
interface ModelJson {
  format: number;
  attach: "head" | "body";
  textureSize: [number, number];
  root: ModelNode;
}
interface ItemFace {
  uv?: [number, number, number, number];
  texture?: string;
  rotation?: number;
}
interface ItemElement {
  from: V3;
  to: V3;
  rotation?: { angle?: number; axis?: "x" | "y" | "z"; origin?: V3; rescale?: boolean };
  faces?: Record<string, ItemFace>;
}
interface ItemJson {
  elements: ItemElement[];
  display?: { head?: { translation?: V3; rotation?: V3; scale?: V3 } };
}

/** Món đồ đã dựng: gắn vào đầu/thân bằng `attach`; `tick(ms)` chạy khung động; `dispose` giải phóng GPU. */
export interface BuiltCosmetic {
  object: THREE.Object3D;
  attach: "head" | "body";
  tick: (ms: number) => void;
  dispose: () => void;
}

/** Texture khung động: một texture, đổi ảnh theo fps (đồng hồ thật, như mod). */
async function animatedTexture(frames: string[], fps: number) {
  const imgs = await Promise.all(frames.map(loadImage));
  const tex = pixelTexture(imgs[0]);
  let shown = 0;
  return {
    tex,
    first: imgs[0],
    tick: (ms: number) => {
      if (imgs.length < 2 || fps <= 0) return;
      const i = Math.floor((ms / 1000) * fps) % imgs.length;
      if (i !== shown) {
        shown = i;
        tex.image = imgs[i];
        tex.needsUpdate = true;
      }
    },
  };
}

function buildModelNode(node: ModelNode, mat: THREE.Material, tw: number, th: number, geoms: THREE.BufferGeometry[], depth = 0): THREE.Group {
  const g = new THREE.Group();
  if (depth > 16) return g;
  const quads: Quad[] = [];
  for (const c of node.cubes ?? []) {
    quads.push(...boxQuads(c.uv[0], c.uv[1], c.origin[0], c.origin[1], c.origin[2], c.size[0], c.size[1], c.size[2], c.inflate ?? 0, !!c.mirror, tw, th));
  }
  if (quads.length) {
    const geo = quadsToGeometry(quads);
    geoms.push(geo);
    g.add(new THREE.Mesh(geo, mat));
  }
  for (const k of node.children ?? []) {
    const child = part(k.pivot ?? [0, 0, 0], k.rotation ?? [0, 0, 0]);
    child.add(buildModelNode(k, mat, tw, th, geoms, depth + 1));
    g.add(child);
  }
  return g;
}

/** Góc của một mặt vật phẩm (giống `ItemModel.corners`). */
function itemCorners(dir: string, a: V3, b: V3): V3[] | null {
  const [x1, y1, z1] = a, [x2, y2, z2] = b;
  switch (dir) {
    case "north": return [[x2, y2, z1], [x2, y1, z1], [x1, y1, z1], [x1, y2, z1]];
    case "south": return [[x1, y2, z2], [x1, y1, z2], [x2, y1, z2], [x2, y2, z2]];
    case "east": return [[x2, y2, z2], [x2, y1, z2], [x2, y1, z1], [x2, y2, z1]];
    case "west": return [[x1, y2, z1], [x1, y1, z1], [x1, y1, z2], [x1, y2, z2]];
    case "up": return [[x1, y2, z1], [x1, y2, z2], [x2, y2, z2], [x2, y2, z1]];
    case "down": return [[x1, y1, z2], [x1, y1, z1], [x2, y1, z1], [x2, y1, z2]];
    default: return null;
  }
}

/** Mặt của mô hình vật phẩm theo texture (#0 thường, #1 động), toạ độ pixel 0–16 như `ItemModel.addElement`. */
function itemQuads(item: ItemJson): { base: Quad[]; anim: Quad[] } {
  const base: Quad[] = [], anim: Quad[] = [];
  for (const e of item.elements ?? []) {
    const r = e.rotation ?? {};
    const angle = r.angle ?? 0, axis = r.axis ?? "y";
    const [ox, oy, oz] = r.origin ?? [8, 8, 8];
    const rad = (angle * Math.PI) / 180, cos = Math.cos(rad), sin = Math.sin(rad);
    const grow = r.rescale && Math.abs(cos) > 1e-4 ? 1 / cos : 1;
    for (const [dir, face] of Object.entries(e.faces ?? {})) {
      const c = itemCorners(dir, e.from, e.to);
      if (!c) continue;
      const [u1, v1, u2, v2] = face.uv ?? [0, 0, 16, 16];
      const uvs: [number, number][] = [[u1, v1], [u1, v2], [u2, v2], [u2, v1]];
      const steps = (((face.rotation ?? 0) / 90) | 0) & 3;
      const p: V3[] = [];
      const uv: [number, number][] = [];
      for (let i = 0; i < 4; i++) {
        const x = c[i][0] - ox, y = c[i][1] - oy, z = c[i][2] - oz;
        let nx = x, ny = y, nz = z;
        if (axis === "x") { ny = (y * cos - z * sin) * grow; nz = (y * sin + z * cos) * grow; }
        else if (axis === "y") { nx = (x * cos + z * sin) * grow; nz = (-x * sin + z * cos) * grow; }
        else if (axis === "z") { nx = (x * cos - y * sin) * grow; ny = (x * sin + y * cos) * grow; }
        p.push([nx + ox, ny + oy, nz + oz]);
        const t = uvs[(i + steps) & 3];
        uv.push([t[0] / 16, t[1] / 16]);
      }
      // (c1 − c0) × (c3 − c0) hướng ra ngoài (như mod).
      const ax = p[1][0] - p[0][0], ay = p[1][1] - p[0][1], az = p[1][2] - p[0][2];
      const bx = p[3][0] - p[0][0], by = p[3][1] - p[0][1], bz = p[3][2] - p[0][2];
      const out: V3 = [ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx];
      (face.texture === "#1" ? anim : base).push({ p, uv, out });
    }
  }
  return { base, anim };
}

const DEG = Math.PI / 180;

/** Chuỗi phép biến đổi `ItemModel.place` (mỗi bước một nhóm lồng nhau, đúng thứ tự PoseStack). */
function itemPlacement(meta: Record<string, unknown>, item: ItemJson): { outer: THREE.Group; inner: THREE.Group; attach: "head" | "body" } {
  const pl = (meta.placement ?? {}) as { mode?: string; attach?: string; translation?: V3; rotation?: V3; scale?: V3 };
  const mode = pl.mode ?? "head";
  const attach = pl.attach === "body" ? "body" : "head";
  let t: V3, r: V3, s: V3;
  if (mode === "head") {
    const h = item.display?.head ?? {};
    t = (h.translation ?? [0, 0, 0]).map((x) => Math.max(-80, Math.min(80, x))) as V3;
    r = h.rotation ?? [0, 0, 0];
    s = (h.scale ?? [1, 1, 1]).map((x) => Math.max(-4, Math.min(4, x))) as V3;
  } else {
    t = pl.translation ?? [0, 0, 0];
    r = pl.rotation ?? [0, 0, 0];
    s = pl.scale ?? [1, 1, 1];
  }
  const chain: THREE.Group[] = [];
  const step = (f: (g: THREE.Group) => void) => {
    const g = new THREE.Group();
    f(g);
    chain.push(g);
  };
  if (mode === "head") step((g) => (g.position.y = -4));
  step((g) => (g.rotation.y = Math.PI));
  step((g) => (mode === "head" ? g.scale.set(0.625, -0.625, -0.625) : g.scale.set(1, -1, -1)));
  step((g) => g.position.set(t[0], t[1], t[2]));
  step((g) => g.rotation.set(r[0] * DEG, r[1] * DEG, r[2] * DEG, "XYZ"));
  step((g) => g.scale.set(s[0], s[1], s[2]));
  step((g) => g.position.set(-8, -8, -8));
  for (let i = 1; i < chain.length; i++) chain[i - 1].add(chain[i]);
  return { outer: chain[0], inner: chain[chain.length - 1], attach };
}

/** Cape: khối 10×16×1 sau lưng, gốc (0, 0, 2), xoay Y 180° và nghiêng 6° như `PlayerCapeModel` khi đứng yên. */
function capeObject(mat: THREE.Material, geoms: THREE.BufferGeometry[]): THREE.Group {
  const g = part([0, 0, 2], [6 * DEG, Math.PI, 0]);
  const geo = quadsToGeometry(boxQuads(0, 0, -5, 0, -1, 10, 16, 1, 0, false, 64, 32));
  geoms.push(geo);
  g.add(new THREE.Mesh(geo, mat));
  return g;
}

export async function buildCosmetic(pack: CosmeticPack): Promise<BuiltCosmetic> {
  const geoms: THREE.BufferGeometry[] = [];
  const mats: THREE.Material[] = [];
  const texs: THREE.Texture[] = [];
  const ticks: ((ms: number) => void)[] = [];
  const dispose = () => {
    geoms.forEach((g) => g.dispose());
    mats.forEach((m) => m.dispose());
    texs.forEach((t) => t.dispose());
  };
  if (pack.kind === "cape") {
    let tex: THREE.Texture;
    if (pack.frames.length) {
      const a = await animatedTexture(pack.frames, pack.fps);
      tex = a.tex;
      ticks.push(a.tick);
    } else {
      tex = pixelTexture(await loadImage(pack.texture!));
    }
    texs.push(tex);
    const mat = new THREE.MeshLambertMaterial({ map: tex, alphaTest: 0.1, side: THREE.DoubleSide });
    mats.push(mat);
    return { object: capeObject(mat, geoms), attach: "body", tick: (ms) => ticks.forEach((f) => f(ms)), dispose };
  }
  const baseTex = pixelTexture(await loadImage(pack.texture!));
  texs.push(baseTex);
  // Đồ mô hình trong game vẽ kiểu entityCutoutNoCull: không bỏ mặt sau.
  const baseMat = new THREE.MeshLambertMaterial({ map: baseTex, alphaTest: 0.1, side: THREE.DoubleSide });
  mats.push(baseMat);
  if (pack.model) {
    const m = pack.model;
    const obj = buildModelNode(m.root, baseMat, m.textureSize[0], m.textureSize[1], geoms);
    return { object: obj, attach: m.attach === "body" ? "body" : "head", tick: () => {}, dispose };
  }
  const item = pack.item!;
  const { outer, inner, attach } = itemPlacement(pack.meta, item);
  const { base, anim } = itemQuads(item);
  const baseGeo = quadsToGeometry(base);
  geoms.push(baseGeo);
  inner.add(new THREE.Mesh(baseGeo, baseMat));
  if (anim.length) {
    let animTex = baseTex;
    if (pack.frames.length) {
      const a = await animatedTexture(pack.frames, pack.fps);
      animTex = a.tex;
      texs.push(animTex);
      ticks.push(a.tick);
    }
    const glow = (pack.meta.placement as { glow?: boolean } | undefined)?.glow !== false;
    // Mặt #1 phát sáng (FULL_BRIGHT trong game) → vật liệu không chịu ánh sáng.
    const animMat = glow
      ? new THREE.MeshBasicMaterial({ map: animTex, alphaTest: 0.1, side: THREE.DoubleSide })
      : new THREE.MeshLambertMaterial({ map: animTex, alphaTest: 0.1, side: THREE.DoubleSide });
    mats.push(animMat);
    const animGeo = quadsToGeometry(anim);
    geoms.push(animGeo);
    inner.add(new THREE.Mesh(animGeo, animMat));
  }
  return { object: outer, attach, tick: (ms) => ticks.forEach((f) => f(ms)), dispose };
}
