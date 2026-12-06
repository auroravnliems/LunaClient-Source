"use client";

import dynamic from "next/dynamic";

// API Tauri chỉ có trong cửa sổ app, nên toàn bộ giao diện chạy phía client.
const App = dynamic(() => import("@/components/App"), { ssr: false });

export default function Page() {
  return <App />;
}
