"use client";

import { useEffect, useRef } from "react";
import * as THREE from "three";
import {
  addLights,
  buildCosmetic,
  buildPlayer,
  idlePose,
  loadImage,
  type BuiltCosmetic,
  type CosmeticPack,
  type PlayerParts,
} from "@/lib/mcmodel";
import s from "./cosmeticViewer.module.css";

export interface ViewerSkin {
  url: string | null;
  slim: boolean;
}

/**
 * Người chơi 3D mặc cosmetics (xem trước trong Tủ đồ). Kéo chuột để xoay; không kéo thì tự xoay chậm. `focus = "back"`
 * quay lưng lại (đang xem cape / đồ sau lưng).
 */
export function CosmeticViewer({
  skin,
  packs,
  focus,
  focusKey,
}: {
  skin: ViewerSkin | null;
  packs: CosmeticPack[];
  focus: "front" | "back";
  /** Đổi giá trị (vd. món đang thử) = quay về hướng `focus` và tạm dừng tự xoay. */
  focusKey?: string;
}) {
  const host = useRef<HTMLDivElement>(null);
  const ctx = useRef<{
    scene: THREE.Scene;
    turn: THREE.Group;
    player: { parts: PlayerParts; dispose: () => void } | null;
    worn: BuiltCosmetic[];
    yaw: number;
    target: number | null;
    dragging: boolean;
    lastDrag: number;
  } | null>(null);

  // Cảnh + vòng vẽ (một lần).
  useEffect(() => {
    const el = host.current;
    if (!el) return;
    const renderer = new THREE.WebGLRenderer({ antialias: true, alpha: true });
    renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    renderer.outputColorSpace = THREE.SRGBColorSpace;
    el.appendChild(renderer.domElement);
    const scene = new THREE.Scene();
    addLights(scene);
    const camera = new THREE.PerspectiveCamera(30, 1, 1, 400);
    // Khung từ dưới chân tới trên mũ cao (≈ −10…49 px).
    camera.position.set(0, 21, -112);
    camera.lookAt(0, 19, 0);
    const turn = new THREE.Group();
    scene.add(turn);
    const c = { scene, turn, player: null, worn: [], yaw: 0.45, target: null, dragging: false, lastDrag: 0 } as NonNullable<typeof ctx.current>;
    ctx.current = c;

    const resize = () => {
      const w = el.clientWidth || 1, h = el.clientHeight || 1;
      renderer.setSize(w, h, false);
      camera.aspect = w / h;
      camera.updateProjectionMatrix();
    };
    resize();
    const ro = new ResizeObserver(resize);
    ro.observe(el);

    let px = 0;
    const down = (e: PointerEvent) => {
      c.dragging = true;
      c.target = null;
      px = e.clientX;
      el.setPointerCapture(e.pointerId);
    };
    const move = (e: PointerEvent) => {
      if (!c.dragging) return;
      c.yaw += (e.clientX - px) * 0.012;
      px = e.clientX;
      c.lastDrag = performance.now();
    };
    const up = () => (c.dragging = false);
    el.addEventListener("pointerdown", down);
    el.addEventListener("pointermove", move);
    el.addEventListener("pointerup", up);
    el.addEventListener("pointercancel", up);

    const start = performance.now();
    let last = start;
    let raf = 0;
    const frame = (now: number) => {
      raf = requestAnimationFrame(frame);
      const dt = Math.min(0.1, (now - last) / 1000);
      last = now;
      if (c.target !== null) {
        // Quay về hướng cần xem theo đường ngắn nhất.
        let d = (c.target - c.yaw) % (Math.PI * 2);
        if (d > Math.PI) d -= Math.PI * 2;
        if (d < -Math.PI) d += Math.PI * 2;
        c.yaw += d * Math.min(1, dt * 6);
        if (Math.abs(d) < 0.002) c.target = null;
      } else if (!c.dragging && now - c.lastDrag > 2500) {
        c.yaw += dt * 0.35;
      }
      turn.rotation.y = c.yaw;
      const ms = now - start;
      if (c.player) idlePose(c.player.parts, ms / 1000);
      c.worn.forEach((w) => w.tick(ms));
      renderer.render(scene, camera);
    };
    raf = requestAnimationFrame(frame);

    return () => {
      cancelAnimationFrame(raf);
      ro.disconnect();
      el.removeEventListener("pointerdown", down);
      el.removeEventListener("pointermove", move);
      el.removeEventListener("pointerup", up);
      el.removeEventListener("pointercancel", up);
      c.worn.forEach((w) => w.dispose());
      c.player?.dispose();
      renderer.dispose();
      renderer.domElement.remove();
      ctx.current = null;
    };
  }, []);

  // Người chơi (đổi skin = dựng lại, giữ đồ đang mặc).
  useEffect(() => {
    let cancelled = false;
    const c = ctx.current;
    if (!c) return;
    (async () => {
      const img = skin?.url ? await loadImage(skin.url).catch(() => null) : null;
      if (cancelled || ctx.current !== c) return;
      const next = buildPlayer(img, !!skin?.slim);
      if (c.player) {
        c.turn.remove(c.player.parts.root);
        c.player.dispose();
      }
      c.player = next;
      c.turn.add(next.parts.root);
      for (const w of c.worn) (w.attach === "head" ? next.parts.head : next.parts.body).add(w.object);
    })();
    return () => {
      cancelled = true;
    };
  }, [skin?.url, skin?.slim]);

  // Đồ đang mặc thử.
  useEffect(() => {
    let cancelled = false;
    const c = ctx.current;
    if (!c) return;
    (async () => {
      const built = (await Promise.all(packs.map((p) => buildCosmetic(p).catch(() => null)))).filter(
        (b): b is BuiltCosmetic => b !== null,
      );
      if (cancelled || ctx.current !== c) {
        built.forEach((b) => b.dispose());
        return;
      }
      c.worn.forEach((w) => {
        w.object.removeFromParent();
        w.dispose();
      });
      c.worn = built;
      if (c.player) for (const w of built) (w.attach === "head" ? c.player.parts.head : c.player.parts.body).add(w.object);
    })();
    return () => {
      cancelled = true;
    };
  }, [packs]);

  useEffect(() => {
    const c = ctx.current;
    if (!c) return;
    c.target = focus === "back" ? Math.PI + 0.35 : 0.45;
    // Đứng yên ~4 giây cho người xem nhìn món đang thử rồi mới tự xoay tiếp.
    c.lastDrag = performance.now() + 1500;
  }, [focus, focusKey]);

  return <div ref={host} className={s.viewer} aria-label="Xem trước nhân vật, kéo để xoay" />;
}

// ------------------------------------------------------------------------------------------------ ảnh nhỏ 3D

let thumbRenderer: THREE.WebGLRenderer | null = null;
let queue: Promise<unknown> = Promise.resolve();

/** Ảnh nhỏ 3D của riêng món đồ (không có người), góc 3/4, tự căn khung. Dùng chung một renderer, chạy lần lượt. */
export function renderThumbnail(pack: CosmeticPack, size = 256): Promise<string> {
  const job = queue.then(async () => {
    if (!thumbRenderer) {
      thumbRenderer = new THREE.WebGLRenderer({ antialias: true, alpha: true, preserveDrawingBuffer: true });
      thumbRenderer.outputColorSpace = THREE.SRGBColorSpace;
    }
    const r = thumbRenderer;
    r.setPixelRatio(1);
    r.setSize(size, Math.round(size * 1.6), false);
    const scene = new THREE.Scene();
    addLights(scene);
    const built = await buildCosmetic(pack);
    // Đặt món vào đúng chỗ trên một người vô hình để giữ hướng / tỉ lệ như khi mặc.
    const stand = buildPlayer(null, false);
    (built.attach === "head" ? stand.parts.head : stand.parts.body).add(built.object);
    const turn = new THREE.Group();
    turn.add(stand.parts.root);
    turn.rotation.y = pack.kind === "cape" ? Math.PI : 0.6;
    scene.add(turn);
    scene.updateMatrixWorld(true);
    const box = new THREE.Box3().setFromObject(built.object);
    stand.parts.root.children.forEach((p) => p.children.forEach((m) => m !== built.object && (m.visible = false)));
    const center = box.getCenter(new THREE.Vector3());
    const dim = box.getSize(new THREE.Vector3());
    const radius = Math.max(dim.x, dim.y / 1.6, dim.z) * 0.78 + 0.5;
    const cam = new THREE.PerspectiveCamera(30, 1 / 1.6, 0.5, 1000);
    const dist = radius / Math.tan((15 * Math.PI) / 180);
    cam.position.set(center.x, center.y + radius * 0.25, center.z - dist);
    cam.lookAt(center);
    built.tick(0);
    r.render(scene, cam);
    const url = r.domElement.toDataURL("image/png");
    built.dispose();
    stand.dispose();
    return url;
  });
  queue = job.catch(() => undefined);
  return job;
}
