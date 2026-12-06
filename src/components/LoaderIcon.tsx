import type { Loader } from "@/lib/api";

// Ký hiệu đơn giản cho từng loader (không dùng logo thương hiệu của dự án khác): ô vát góc, chữ Latin.
// Khoá là chuỗi để loader mới (vd. "horizon") không làm vỡ kiểu; loader lạ dùng màu mặc định + chữ cái đầu.
const STYLE: Record<string, { bg: string; letter: string }> = {
  vanilla: { bg: "linear-gradient(135deg,#5fbf4a,#2f7a28)", letter: "V" },
  fabric: { bg: "linear-gradient(135deg,#e2cfa4,#9c8460)", letter: "F" },
  quilt: { bg: "linear-gradient(135deg,#c084fc,#6d28d9)", letter: "Q" },
  forge: { bg: "linear-gradient(135deg,#7b8494,#353c49)", letter: "Fo" },
  neoforge: { bg: "linear-gradient(135deg,#f5a524,#c2620a)", letter: "N" },
  horizon: { bg: "linear-gradient(135deg,#55edff,#8654de 55%,#ef48e8)", letter: "H" },
};

export function LoaderIcon({ loader, size = 34 }: { loader: Loader; size?: number }) {
  const st = STYLE[loader] ?? { bg: "linear-gradient(135deg,#8b7cff,#4b3a9e)", letter: String(loader).slice(0, 1).toUpperCase() };
  const c = Math.max(4, Math.round(size * 0.24));
  return (
    <span
      aria-hidden
      style={{
        width: size,
        height: size,
        flex: "none",
        display: "grid",
        placeItems: "center",
        background: st.bg,
        clipPath: `polygon(0 0, calc(100% - ${c}px) 0, 100% ${c}px, 100% 100%, 0 100%)`,
        color: "#fff",
        fontFamily: "var(--font-display)",
        fontWeight: 700,
        fontSize: Math.round(size * 0.4),
        letterSpacing: "0.02em",
        textShadow: "0 1px 2px rgba(0,0,0,.35)",
      }}
    >
      {st.letter}
    </span>
  );
}
