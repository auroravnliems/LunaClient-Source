"use client";

import { useEffect, useState } from "react";
import { api, type ServerStatus } from "./api";

type Entry = { at: number; status: ServerStatus | null; error: string | null };
const cache = new Map<string, Entry>();
const inflight = new Map<string, Promise<Entry>>();
const TTL = 60_000;

function fetchStatus(address: string): Promise<Entry> {
  const hit = cache.get(address);
  if (hit && Date.now() - hit.at < TTL) return Promise.resolve(hit);
  let p = inflight.get(address);
  if (!p) {
    p = api
      .pingServer(address)
      .then((status) => ({ at: Date.now(), status, error: null }))
      .catch((e) => ({ at: Date.now(), status: null, error: String(e) }))
      .then((entry) => {
        cache.set(address, entry);
        inflight.delete(address);
        return entry;
      });
    inflight.set(address, p);
  }
  return p;
}

/** Trạng thái server (số người chơi, ping, MOTD), lưu đệm 60 giây giữa các trang. */
export function useServerStatus(address: string) {
  const [entry, setEntry] = useState<Entry | null>(() => cache.get(address) ?? null);
  useEffect(() => {
    let alive = true;
    const load = () => fetchStatus(address).then((e) => alive && setEntry(e));
    load();
    const timer = window.setInterval(load, TTL);
    return () => {
      alive = false;
      window.clearInterval(timer);
    };
  }, [address]);
  return { status: entry?.status ?? null, error: entry?.error ?? null, loading: !entry };
}
