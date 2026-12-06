"use client";

import { Check, ChevronsUpDown, Plus } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { cx, loaderLabel } from "@/lib/format";
import { useStore } from "@/lib/store";
import { LoaderIcon } from "./LoaderIcon";
import s from "./picker.module.css";

/** Chọn phiên bản đang chơi (cạnh nút Chơi ở trang chủ): khung vát, danh sách thả xuống trượt mở. */
export function InstancePicker() {
  const { instances, selected, selectInstance, setView } = useStore();
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const close = (e: MouseEvent) => !ref.current?.contains(e.target as Node) && setOpen(false);
    const esc = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    document.addEventListener("mousedown", close);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("mousedown", close);
      document.removeEventListener("keydown", esc);
    };
  }, [open]);

  return (
    <div className={s.wrap} ref={ref} data-open={open || undefined}>
      <button className={s.trigger} onClick={() => setOpen((o) => !o)} aria-expanded={open} aria-haspopup="listbox">
        {selected ? (
          <>
            <LoaderIcon loader={selected.loader} />
            <span className={s.text}>
              <small>Phiên bản</small>
              <strong className="truncate">{selected.name}</strong>
            </span>
          </>
        ) : (
          <span className={s.text}>
            <small>Phiên bản</small>
            <strong>Chưa có — bấm để tạo</strong>
          </span>
        )}
        <ChevronsUpDown className={s.chev} />
      </button>
      {open && (
        <div className={s.menu} role="listbox" aria-label="Chọn phiên bản">
          {instances.map((i) => (
            <button
              key={i.id}
              role="option"
              aria-selected={i.id === selected?.id}
              className={cx(s.item, i.id === selected?.id && s.active)}
              onClick={() => {
                selectInstance(i.id);
                setOpen(false);
              }}
            >
              <LoaderIcon loader={i.loader} size={28} />
              <span className={s.text}>
                <strong className="truncate">{i.name}</strong>
                <span className={s.meta}>
                  {i.gameVersion} · {loaderLabel[i.loader] ?? i.loader}
                </span>
              </span>
              {i.id === selected?.id && <Check className={s.check} />}
            </button>
          ))}
          <button
            className={cx(s.item, s.create)}
            onClick={() => {
              setOpen(false);
              setView("create");
            }}
          >
            <Plus /> Tạo phiên bản mới
          </button>
        </div>
      )}
    </div>
  );
}
