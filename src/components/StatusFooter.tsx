import { useState } from "react";
import {
  NetworkInfo,
  ServerInfo,
  TestPhase,
  TestSummary,
} from "../types/telemetry";

interface StatusFooterProps {
  phase: TestPhase;
  isRunning: boolean;
  statusMessage: string;
  activeServer: ServerInfo | null;
  summary: TestSummary | null;
  networkInfo: NetworkInfo | null;
  showIp: boolean;
}

function buildTextReport(
  s: TestSummary,
  net: NetworkInfo | null,
  showIp: boolean
): string {
  const lines = [
    `HowFaSt Telemetry Report (${s.engine.toUpperCase()})`,
    `Server: ${s.server.name} (${s.server.location})`,
  ];

  if (net) {
    const link = [net.interfaceType, net.linkSpeed].filter(Boolean).join(" / ");
    if (link) lines.push(`Link: ${link}`);
    if (net.isp) {
      lines.push(`ISP: ${net.isp}${net.asn ? ` (${net.asn})` : ""}`);
    }
    if (net.dnsLookupMs !== null) {
      lines.push(`DNS Lookup: ${net.dnsLookupMs.toFixed(1)} ms`);
    }
    if (net.publicIp) {
      lines.push(`Public IP: ${showIp ? net.publicIp : "[REDACTED]"}`);
    }
  }

  lines.push(
    `Download: ${s.downloadMbps.toFixed(2)} Mbps`,
    `Upload: ${s.uploadMbps.toFixed(2)} Mbps`,
    `Idle Ping: ${s.idlePingMs.toFixed(2)} ms (Jitter: ${s.idleJitterMs.toFixed(2)} ms)`,
    `Loaded DL Ping: ${s.dlLoadedPingMs !== null ? `${s.dlLoadedPingMs.toFixed(2)} ms` : "n/a"} (+${s.dlBloatMs.toFixed(1)} ms bloat)`,
    `Loaded UL Ping: ${s.ulLoadedPingMs !== null ? `${s.ulLoadedPingMs.toFixed(2)} ms` : "n/a"} (+${s.ulBloatMs.toFixed(1)} ms bloat)`,
    `Probe Loss: ${s.probeLossPct.toFixed(2)}%`
  );

  if (s.tcpRetransPct !== null) {
    lines.push(`TCP Retransmissions: ${s.tcpRetransPct.toFixed(2)}%`);
  }
  lines.push(`Steadiness Grade: ${s.grade}`);
  return lines.join("\n");
}

function buildJsonReport(
  s: TestSummary,
  net: NetworkInfo | null,
  showIp: boolean
): string {
  const sanitizedNet = net
    ? {
        ...net,
        publicIp: net.publicIp ? (showIp ? net.publicIp : "[REDACTED]") : null,
      }
    : null;

  return JSON.stringify(
    {
      ...s,
      network: sanitizedNet,
    },
    null,
    2
  );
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
  networkInfo,
  showIp,
}: StatusFooterProps) {
  const [copiedMode, setCopiedMode] = useState<"text" | "json" | null>(null);

  const handleCopy = async (mode: "text" | "json") => {
    if (!summary) return;
    const payload =
      mode === "text"
        ? buildTextReport(summary, networkInfo, showIp)
        : buildJsonReport(summary, networkInfo, showIp);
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
