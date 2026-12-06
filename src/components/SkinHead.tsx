"use client";

import type { CSSProperties } from "react";
import type { Account } from "@/lib/api";
import s from "./skin.module.css";

/** Mặt nhân vật cắt từ ảnh skin 64×64 (mặt ở 8,8; lớp mũ ở 40,8). Không có skin thì hiện chữ cái đầu. */
export function SkinHead({ account, size = 32 }: { account: Account | null; size?: number }) {
  const style = { "--size": `${size}px` } as CSSProperties;
  if (!account) {
    return <span className={`${s.head} ${s.empty}`} style={style} />;
  }
  if (account.skinUrl) {
    const url = `url("${account.skinUrl}")`;
    return (
      <span className={s.head} style={style}>
        <span className={s.face} style={{ backgroundImage: url }} />
        <span className={s.hat} style={{ backgroundImage: url }} />
      </span>
    );
  }
  return (
    <span className={`${s.head} ${s.letter}`} data-model={account.skinModel} style={style}>
      {account.name.slice(0, 1).toUpperCase()}
    </span>
  );
}
