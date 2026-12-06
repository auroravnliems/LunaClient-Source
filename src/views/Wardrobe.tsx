"use client";

import { Check, Lock } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { CosmeticViewer, renderThumbnail } from "@/components/CosmeticViewer";
import { Page } from "@/components/Page";
import { api, errorText, type CosmeticItem, type CosmeticPack, type PreviewSkin, type WardrobeView } from "@/lib/api";
import { useStore } from "@/lib/store";
import s from "./wardrobe.module.css";

const SLOTS: { id: string; label: string }[] = [
  { id: "cape", label: "Cape" },
  { id: "head", label: "Đầu" },
  { id: "back", label: "Lưng" },
  { id: "shoulder", label: "Vai" },
  { id: "hip", label: "Hông" },
];

const ACCESS_LABEL: Record<string, string> = { free: "Miễn phí", plus: "LunaClient+", grant: "Quà tặng" };

const SKIN_NOTE: Record<PreviewSkin["source"], string> = {
  account: "Skin tài khoản của bạn",
  default: "Skin mặc định (tài khoản offline) — người khác cũng thấy skin này",
  none: "Chưa có skin (tải một bản game để hiện skin mặc định)",
};

const packKey = (c: CosmeticItem) => `${c.id}@${c.version}`;

/**
 * Tủ đồ cosmetics (tải từ máy chủ — món mới không cần bản launcher mới). Xem danh mục không cần đăng nhập; mặc đồ cần
 * tài khoản LunaClient. Quyền sở hữu do máy chủ kiểm: người khác chỉ thấy món bạn thật sự sở hữu.
 * Bên trái: nhân vật 3D với skin thật (offline = skin mặc định game chọn) mặc đồ đang mặc; rê chuột lên một món để mặc thử.
 */
export function Wardrobe() {
  const { toast, setView, accounts } = useStore();
  const [data, setData] = useState<WardrobeView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [slot, setSlot] = useState("cape");
  const [busy, setBusy] = useState<string | null>(null);
  const [skin, setSkin] = useState<PreviewSkin | null>(null);
  const [hover, setHover] = useState<CosmeticItem | null>(null);
  const [shown, setShown] = useState<CosmeticPack[]>([]);
  const [thumbs, setThumbs] = useState<Record<string, string>>({});
  const packs = useRef(new Map<string, Promise<CosmeticPack>>());
  const hoverTimer = useRef<number | undefined>(undefined);

  const pack = useCallback((c: CosmeticItem) => {
    const key = packKey(c);
    let p = packs.current.get(key);
    if (!p) {
      p = api.cosmeticPack(c.id, c.version);
      p.catch(() => packs.current.delete(key));
      packs.current.set(key, p);
    }
    return p;
  }, []);

  const load = useCallback(() => {
    setError(null);
    api
      .cosmeticsView()
      .then(setData)
      .catch((e) => setError(errorText(e)));
  }, []);
  useEffect(load, [load]);

  const selectedId = accounts.find((a) => a.selected)?.id ?? null;
  useEffect(() => {
    api
      .previewSkin()
      .then(setSkin)
      .catch(() => setSkin(null));
  }, [selectedId]);

  const items = useMemo(() => (data?.catalog ?? []).filter((c) => c.kind === slot), [data, slot]);
  const wardrobe = data?.wardrobe ?? null;
  const equipped = wardrobe?.equipped[slot] ?? null;

  // Đồ hiện trên nhân vật: đồ đang mặc ở mọi ô, ô đang rê chuột thay bằng món đang thử.
  const wearing = useMemo(() => {
    const byId = new Map((data?.catalog ?? []).map((c) => [c.id, c]));
    const list: CosmeticItem[] = [];
    for (const sl of SLOTS) {
      if (hover && hover.kind === sl.id) {
        list.push(hover);
        continue;
      }
      const id = wardrobe?.equipped[sl.id];
      const item = id ? byId.get(id) : undefined;
      if (item) list.push(item);
    }
    return list;
  }, [data, wardrobe, hover]);
  const wearingKey = wearing.map(packKey).join(",");

  useEffect(() => {
    let cancelled = false;
    Promise.all(wearing.map((c) => pack(c).catch(() => null))).then((list) => {
      if (!cancelled) setShown(list.filter((p): p is CosmeticPack => p !== null));
    });
    return () => {
      cancelled = true;
    };
    // wearingKey thay cho wearing: chỉ dựng lại khi đồ thật sự đổi.
  }, [wearingKey, pack]);

  // Ảnh nhỏ 3D cho mô hình (cape giữ ảnh xem trước của máy chủ).
  useEffect(() => {
    let cancelled = false;
    for (const c of items) {
      const key = packKey(c);
      if (c.kind === "cape" || thumbs[key]) continue;
      pack(c)
        .then((p) => renderThumbnail(p))
        .then((url) => {
          if (!cancelled) setThumbs((t) => ({ ...t, [key]: url }));
        })
        .catch(() => {});
    }
    return () => {
      cancelled = true;
    };
  }, [items, pack]);

  const onHover = (c: CosmeticItem | null) => {
    window.clearTimeout(hoverTimer.current);
    hoverTimer.current = window.setTimeout(() => setHover(c), c ? 120 : 250);
  };

  const toggle = async (item: CosmeticItem) => {
    if (!wardrobe) {
      setView("accounts");
      toast("info", "Đăng nhập tài khoản LunaClient (miễn phí, bằng Discord) để mặc cosmetics.");
      return;
    }
    const isOn = equipped === item.id;
    setBusy(item.id);
    try {
      const w = await api.cosmeticsEquip(slot, isOn ? null : item.id);
      setData((d) => (d ? { ...d, wardrobe: w } : d));
      toast("success", isOn ? `Đã tháo ${item.name}` : `Đang mặc ${item.name} — người dùng LunaClient khác sẽ thấy sau vài giây`);
    } catch (e) {
      toast("error", errorText(e));
    } finally {
      setBusy(null);
    }
  };

  // Cape, đồ sau lưng và trượng đeo sau vai: quay lưng lại cho dễ thấy.
  const backFocus = ["cape", "back", "shoulder"].includes(hover?.kind ?? slot);

  return (
    <Page
      word="STYLE"
      icon="wardrobe"
      eyebrow="Cosmetics"
      title="Tủ đồ"
      sub="Cape, mũ, cánh… tải từ máy chủ. Chỉ người thật sự sở hữu mới hiện cho người khác thấy."
    >
      <div className={s.layout}>
        <aside className={s.stage}>
          <div className={s.canvas}>
            <CosmeticViewer
              skin={skin ? { url: skin.url, slim: skin.slim } : null}
              packs={shown}
              focus={backFocus ? "back" : "front"}
              focusKey={hover?.id ?? slot}
            />
          </div>
          <div className={s.caption}>
            <strong>{hover ? `Mặc thử: ${hover.name}` : skin?.name || "Nhân vật"}</strong>
            <small>{skin ? SKIN_NOTE[skin.source] : "Đang tải skin…"}</small>
            <small>Kéo để xoay · rê chuột lên một món để mặc thử</small>
          </div>
        </aside>

        <div className={s.side}>
          <div className={s.bar}>
            <div className="seg" role="tablist" aria-label="Ô trang phục">
              {SLOTS.map((sl) => (
                <button
                  key={sl.id}
                  role="tab"
                  aria-pressed={slot === sl.id}
                  onClick={() => {
                    window.clearTimeout(hoverTimer.current);
                    setHover(null);
                    setSlot(sl.id);
                  }}
                >
                  {sl.label}
                  {wardrobe?.equipped[sl.id] && <span className={s.dot} aria-label="đang mặc" />}
                </button>
              ))}
            </div>
            {data && !wardrobe && (
              <button className="btn btn-sm" onClick={() => setView("accounts")}>
                Đăng nhập để mặc đồ
              </button>
            )}
          </div>

          {error ? (
            <div className="empty">
              {error}
              <button className="btn btn-sm" onClick={load}>
                Thử lại
              </button>
            </div>
          ) : !data ? (
            <div className="empty">
              <span className="spinner" aria-hidden /> Đang tải tủ đồ…
            </div>
          ) : items.length === 0 ? (
            <div className="empty">Chưa có món nào ở ô này — sắp có!</div>
          ) : (
            <div className={s.grid}>
              {items.map((c) => {
                const owned = !!wardrobe?.owned.includes(c.id);
                const isOn = equipped === c.id;
                const locked = !!wardrobe && !owned;
                const thumb = c.kind === "cape" ? c.previewUrl : thumbs[packKey(c)];
                return (
                  // Bọc ngoài để thẻ bị khoá (nút disabled không nhận sự kiện chuột) vẫn mặc thử được.
                  <div key={c.id} className={s.cell} onMouseEnter={() => onHover(c)} onMouseLeave={() => onHover(null)}>
                    <button
                      className={s.item}
                      data-wearing={isOn}
                      data-locked={locked}
                      disabled={busy !== null || locked}
                      onClick={() => void toggle(c)}
                      onFocus={() => onHover(c)}
                      onBlur={() => onHover(null)}
                      title={locked ? `${ACCESS_LABEL[c.access] ?? c.access} — bạn chưa sở hữu` : isOn ? "Bấm để tháo" : "Bấm để mặc"}
                    >
                      <span className={s.preview}>
                        {thumb ? (
                          <img src={thumb} alt="" loading="lazy" draggable={false} />
                        ) : (
                          <span className="spinner" aria-hidden />
                        )}
                        {c.animated && <span className={s.anim}>ĐỘNG</span>}
                      </span>
                      <span className={s.meta}>
                        <strong>{c.name}</strong>
                        <small data-access={c.access}>{ACCESS_LABEL[c.access] ?? c.access}</small>
                      </span>
                      <span className={s.state} aria-hidden>
                        {isOn ? <Check size={16} /> : locked ? <Lock size={14} /> : null}
                      </span>
                    </button>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      </div>
    </Page>
  );
}
