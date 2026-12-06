"use client";

import { ShieldAlert, ShieldCheck, ShieldX } from "lucide-react";
import type { ScanReport, Severity } from "@/lib/api";
import { Modal } from "./Modal";

const VERDICT = {
  safe: { label: "An toàn", chip: "chip chip-success", Icon: ShieldCheck },
  suspicious: { label: "Đáng ngờ", chip: "chip chip-warning", Icon: ShieldAlert },
  dangerous: { label: "Nguy hiểm", chip: "chip chip-danger", Icon: ShieldX },
};

const SEVERITY: Record<Severity, string> = {
  info: "Thông tin",
  low: "Thấp",
  medium: "Trung bình",
  high: "Cao",
  critical: "Nghiêm trọng",
};

export function VerdictChip({ report }: { report: ScanReport }) {
  const v = VERDICT[report.verdict];
  return (
    <span className={v.chip} title={report.findings.map((f) => f.title).join("\n") || "Không phát hiện gì bất thường"}>
      <v.Icon /> {v.label}
    </span>
  );
}

export function ScanReportModal({ reports, onClose, title }: { reports: ScanReport[]; onClose: () => void; title?: string }) {
  const order = { dangerous: 0, suspicious: 1, safe: 2 };
  const sorted = [...reports].sort((a, b) => order[a.verdict] - order[b.verdict]);
  return (
    <Modal title={title ?? "Kết quả quét"} onClose={onClose} wide>
      <p className="hint" style={{ marginTop: 0 }}>
        Quét tĩnh tìm mẫu mã độc đã biết (fractureiser, trộm token Discord/trình duyệt, tự chạy cùng Windows…). File bị đánh giá
        nguy hiểm được chuyển vào thư mục cách ly, không xoá hẳn.
      </p>
      <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
        {sorted.map((r) => (
          <div key={r.file} className="card" style={{ padding: 12 }}>
            <div className="row">
              <strong className="grow truncate">{r.file}</strong>
              {r.verifiedSource && <span className="chip">Nguồn: {r.verifiedSource}</span>}
              <VerdictChip report={r} />
            </div>
            {r.findings.length > 0 && (
              <ul style={{ margin: "8px 0 0", paddingLeft: 18, fontSize: 12.5 }}>
                {r.findings.map((f, i) => (
                  <li key={i} style={{ marginBottom: 3 }}>
                    <strong>{SEVERITY[f.severity]}:</strong> {f.title}
                    <span className="faint mono"> — {f.location}</span>
                  </li>
                ))}
              </ul>
            )}
          </div>
        ))}
        {sorted.length === 0 && <div className="empty">Không có file nào để quét.</div>}
      </div>
    </Modal>
  );
}
