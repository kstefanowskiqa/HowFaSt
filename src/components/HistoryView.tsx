import { useState } from "react";
import {
  HistoryEntry,
  HistoryFilter,
  SteadinessGrade,
  ThemeMode,
} from "../types/telemetry";
import { TrendCanvas } from "./TrendCanvas";

interface HistoryViewProps {
  entries: HistoryEntry[];
  filter: HistoryFilter;
  onFilterChange: (f: HistoryFilter) => void;
  loading: boolean;
  error: string | null;
  theme: ThemeMode;
  onDeleteEntry: (id: number) => void;
  onClearAll: () => void;
  onFetchCsv: () => Promise<string>;
}

function formatDateTime(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  const yyyy = d.getFullYear();
  const mm = String(d.getMonth() + 1).padStart(2, "0");
  const dd = String(d.getDate()).padStart(2, "0");
  const hh = String(d.getHours()).padStart(2, "0");
  const mi = String(d.getMinutes()).padStart(2, "0");
  return `${yyyy}-${mm}-${dd} ${hh}:${mi}`;
}

function gradeTone(grade: SteadinessGrade): string {
  if (grade === "A+" || grade === "A") return "good";
  if (grade === "B" || grade === "C") return "mid";
  return "bad";
}

async function copyText(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    const area = document.createElement("textarea");
    area.value = text;
    document.body.appendChild(area);
    area.select();
    const ok = document.execCommand("copy");
    document.body.removeChild(area);
    return ok;
  }
}

export function HistoryView({
  entries,
  filter,
  onFilterChange,
  loading,
  error,
  theme,
  onDeleteEntry,
  onClearAll,
  onFetchCsv,
}: HistoryViewProps) {
  const [confirmClear, setConfirmClear] = useState<boolean>(false);
  const [csvFeedback, setCsvFeedback] = useState<string | null>(null);

  const avgDl =
    entries.length > 0
      ? entries.reduce((s, e) => s + e.downloadMbps, 0) / entries.length
      : null;
  const avgUl =
    entries.length > 0
      ? entries.reduce((s, e) => s + e.uploadMbps, 0) / entries.length
      : null;
  const avgBloat =
    entries.length > 0
      ? entries.reduce((s, e) => s + Math.max(e.dlBloatMs, e.ulBloatMs), 0) /
        entries.length
      : null;

  const handleDownloadCsv = async () => {
    try {
      const csv = await onFetchCsv();
      const stamp = new Date().toISOString().slice(0, 10);
      const blob = new Blob([csv], { type: "text/csv;charset=utf-8;" });
      const url = URL.createObjectURL(blob);
      const link = document.createElement("a");
      link.href = url;
      link.download = `howfast-history-${stamp}.csv`;
      document.body.appendChild(link);
      link.click();
      document.body.removeChild(link);
      URL.revokeObjectURL(url);
      setCsvFeedback("EXPORTED");
      setTimeout(() => setCsvFeedback(null), 1600);
    } catch {
      setCsvFeedback("ERR");
      setTimeout(() => setCsvFeedback(null), 1600);
    }
  };

  const handleCopyCsv = async () => {
    try {
      const csv = await onFetchCsv();
      const ok = await copyText(csv);
      if (ok) {
        setCsvFeedback("COPIED");
        setTimeout(() => setCsvFeedback(null), 1600);
      }
    } catch {
      setCsvFeedback("ERR");
      setTimeout(() => setCsvFeedback(null), 1600);
    }
  };

  const handleClearClick = () => {
    if (!confirmClear) {
      setConfirmClear(true);
      setTimeout(() => setConfirmClear(false), 3000);
      return;
    }
    setConfirmClear(false);
    onClearAll();
  };

  return (
    <main className="history-shell">
      <div className="history-toolbar">
        <div className="history-toolbar-left">
          <div className="segment-control" role="group" aria-label="Engine filter">
            <button
              type="button"
              className={`segment-btn ${filter === "all" ? "active" : ""}`}
              onClick={() => onFilterChange("all")}
            >
              ALL
            </button>
            <button
              type="button"
              className={`segment-btn ${filter === "ndt7" ? "active" : ""}`}
              onClick={() => onFilterChange("ndt7")}
            >
              NDT7
            </button>
            <button
              type="button"
              className={`segment-btn ${filter === "librespeed" ? "active" : ""}`}
              onClick={() => onFilterChange("librespeed")}
            >
              LIBRESPEED
            </button>
          </div>

          <div className="history-summary-stats">
            <span>{loading ? "LOADING..." : `${entries.length} RUNS`}</span>
            {avgDl !== null && <span>AVG DL {avgDl.toFixed(1)} Mbps</span>}
            {avgUl !== null && <span>AVG UL {avgUl.toFixed(1)} Mbps</span>}
            {avgBloat !== null && <span>AVG BLOAT +{avgBloat.toFixed(1)} ms</span>}
          </div>
        </div>

        <div className="history-toolbar-right">
          <button
            type="button"
            className={`tool-btn ${csvFeedback === "EXPORTED" ? "ok" : ""}`}
            disabled={entries.length === 0}
            onClick={handleDownloadCsv}
          >
            {csvFeedback === "EXPORTED" ? "SAVED CSV" : "EXPORT CSV"}
          </button>
          <button
            type="button"
            className={`tool-btn ${csvFeedback === "COPIED" ? "ok" : ""}`}
            disabled={entries.length === 0}
            onClick={handleCopyCsv}
          >
            {csvFeedback === "COPIED" ? "COPIED CSV" : "COPY CSV"}
          </button>
          <button
            type="button"
            className={`tool-btn ${confirmClear ? "danger" : ""}`}
            disabled={entries.length === 0}
            onClick={handleClearClick}
          >
            {confirmClear ? "CONFIRM CLEAR?" : "CLEAR ALL"}
          </button>
        </div>
      </div>

      <TrendCanvas entries={entries} theme={theme} />

      <section className="history-table-wrap" aria-label="Measurement history table">
        {error && <div className="history-empty warn">DB ERROR: {error}</div>}
        {!error && entries.length === 0 ? (
          <div className="history-empty">
            NO RECORDED MEASUREMENTS — RUN A TEST IN LIVE VIEW TO POPULATE SQLITE HISTORY.
          </div>
        ) : (
          <table className="history-table">
            <thead>
              <tr>
                <th>DATE / TIME</th>
                <th>ENGINE</th>
                <th>SERVER</th>
                <th>LINK / ISP</th>
                <th className="num">DL (Mbps)</th>
                <th className="num">UL (Mbps)</th>
                <th className="num">IDLE</th>
                <th className="num">BLOAT (DL/UL)</th>
                <th className="num">LOSS</th>
                <th className="center">GRADE</th>
                <th className="center">DEL</th>
              </tr>
            </thead>
            <tbody>
              {entries.map((row) => {
                const linkMeta = [row.interfaceType, row.linkSpeed]
                  .filter(Boolean)
                  .join(" · ");
                const ispMeta = row.isp ?? "--";
                const maxBloat = Math.max(row.dlBloatMs, row.ulBloatMs);
                return (
                  <tr key={row.id}>
                    <td className="mono">{formatDateTime(row.timestamp)}</td>
                    <td className="mono muted">{row.engine.toUpperCase()}</td>
                    <td className="truncate" title={`${row.serverName} (${row.serverLocation})`}>
                      {row.serverName}
                    </td>
                    <td className="truncate muted" title={`${linkMeta} — ${ispMeta}`}>
                      {linkMeta ? `${linkMeta} · ${ispMeta}` : ispMeta}
                    </td>
                    <td className="num mono dl">{row.downloadMbps.toFixed(1)}</td>
                    <td className="num mono ul">{row.uploadMbps.toFixed(1)}</td>
                    <td className="num mono">{row.idlePingMs.toFixed(1)} ms</td>
                    <td className={`num mono ${maxBloat >= 60 ? "warn" : ""}`}>
                      +{row.dlBloatMs.toFixed(0)} / +{row.ulBloatMs.toFixed(0)} ms
                    </td>
                    <td className={`num mono ${row.probeLossPct >= 2 ? "warn" : ""}`}>
                      {row.probeLossPct.toFixed(1)}%
                    </td>
                    <td className="center">
                      <span className={`table-grade ${gradeTone(row.grade)}`}>
                        {row.grade}
                      </span>
                    </td>
                    <td className="center">
                      <button
                        type="button"
                        className="row-del-btn"
                        onClick={() => onDeleteEntry(row.id)}
                        title="Delete entry"
                        aria-label={`Delete run ${row.id}`}
                      >
                        ×
                      </button>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        )}
      </section>
    </main>
  );
}
