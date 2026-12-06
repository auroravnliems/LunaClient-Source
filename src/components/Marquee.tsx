import s from "./marquee.module.css";

/** Dải chữ chạy vô tận (2 hàng giống nhau nối đuôi, chỉ transform; rê chuột thì chậm lại). Trang trí, không đọc màn hình. */
export function Marquee({ items, alt = false }: { items: string[]; alt?: boolean }) {
  const row = [...items, ...items];
  return (
    <div className={`${s.marquee} ${alt ? s.alt : ""}`} aria-hidden data-deco>
      <div className={s.track}>
        {[0, 1].map((k) => (
          <div className={s.row} key={k}>
            {row.map((t, n) => (
              <span key={`${k}-${n}`} className={n % 2 ? s.o : undefined}>
                {t}
                <i>✦</i>
              </span>
            ))}
          </div>
        ))}
      </div>
    </div>
  );
}
