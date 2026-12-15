import { useState } from "react";
import { ServerInfo, TestPhase, TestSummary } from "../types/telemetry";

interface StatusFooterProps {
  phase: TestPhase;
  isRunning: boolean;
  statusMessage: string;
  activeServer: ServerInfo | null;
  summary: TestSummary | null;
}

function buildTextReport(s: TestSummary): string {
  const lines = [
    `HowFaSt Telemetry Report (${s.engine.toUpperCase()})`,
    `Server: ${s.server.name} (${s.server.location})`,
    `Download: ${s.downloadMbps.toFixed(2)} Mbps`,
    `Upload: ${s.uploadMbps.toFixed(2)} Mbps`,
    `Idle Ping: ${s.idlePingMs.toFixed(2)} ms (Jitter: ${s.idleJitterMs.toFixed(2)} ms)`,
    `Loaded DL Ping: ${s.dlLoadedPingMs !== null ? `${s.dlLoadedPingMs.toFixed(2)} ms` : "n/a"} (+${s.dlBloatMs.toFixed(1)} ms bloat)`,
    `Loaded UL Ping: ${s.ulLoadedPingMs !== null ? `${s.ulLoadedPingMs.toFixed(2)} ms` : "n/a"} (+${s.ulBloatMs.toFixed(1)} ms bloat)`,
    `Probe Loss: ${s.probeLossPct.toFixed(2)}%`,
  ];
  if (s.tcpRetransPct !== null) {
    lines.push(`TCP Retransmissions: ${s.tcpRetransPct.toFixed(2)}%`);
  }
  lines.push(`Steadiness Grade: ${s.grade}`);
  return lines.join("\n");
}

async function copyToClipboard(text: string): Promise<boolean> {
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

export function StatusFooter({
  phase,
  isRunning,
  statusMessage,
  activeServer,
  summary,
}: StatusFooterProps) {
  const [copiedMode, setCopiedMode] = useState<"text" | "json" | null>(null);

  const handleCopy = async (mode: "text" | "json") => {
    if (!summary) return;
    const payload =
      mode === "text"
        ? buildTextReport(summary)
        : JSON.stringify(summary, null, 2);
    const ok = await copyToClipboard(payload);
    if (ok) {
      setCopiedMode(mode);
      setTimeout(() => setCopiedMode(null), 1600);
    }
  };

  const indicatorClass = isRunning
    ? "running"
    : phase === "completed"
      ? "done"
      : phase === "error" || phase === "aborted"
        ? "error"
        : "";

  return (
    <footer className="status-footer">
      <div className="footer-left">
        <span className={`status-square ${indicatorClass}`} />
        <span className="footer-msg">{statusMessage}</span>
        {activeServer && (
          <span className="footer-node">
            // {activeServer.name} ({activeServer.location})
          </span>
        )}
      </div>

      <div className="footer-actions">
        {summary && (
          <>
            <button
              type="button"
              className={`copy-btn ${copiedMode === "text" ? "copied" : ""}`}
              onClick={() => handleCopy("text")}
            >
              {copiedMode === "text" ? "COPIED TEXT" : "COPY TEXT"}
            </button>
            <button
              type="button"
              className={`copy-btn ${copiedMode === "json" ? "copied" : ""}`}
              onClick={() => handleCopy("json")}
            >
              {copiedMode === "json" ? "COPIED JSON" : "COPY JSON"}
            </button>
          </>
        )}
      </div>
    </footer>
  );
}
