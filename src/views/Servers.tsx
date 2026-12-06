"use client";

import { Page } from "@/components/Page";
import { ServerCard } from "@/components/ServerCard";
import { useStore } from "@/lib/store";

export function Servers() {
  const { boot, selected } = useStore();
  return (
    <Page
      word="SERVERS"
      icon="servers"
      eyebrow="Hẹn gặp trong game"
      title="Máy chủ"
      sub={
        <>
          Server cài sẵn được ghim cố định đầu danh sách Multiplayer, người chơi không đẩy xuống hay xoá được.
          {selected ? ` Nút "Vào server" dùng phiên bản ${selected.name}.` : ""}
        </>
      }
    >
      <div className="stack">
        {boot.servers.map((sv) => (
          <ServerCard key={sv.address} server={sv} large />
        ))}
        {boot.servers.length === 0 && <div className="card empty">Bản build này chưa có server cài sẵn.</div>}
      </div>
    </Page>
  );
}
