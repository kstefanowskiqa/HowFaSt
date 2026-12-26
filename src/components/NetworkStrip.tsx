import { NetworkInfo } from "../types/telemetry";

interface NetworkStripProps {
  info: NetworkInfo | null;
  loading: boolean;
  showIp: boolean;
  onToggleIp: () => void;
  onRefresh: () => void;
  isRunning: boolean;
}

export function NetworkStrip({
  info,
  loading,
  showIp,
  onToggleIp,
  onRefresh,
  isRunning,
}: NetworkStripProps) {
  const linkLabel = info
    ? [info.interfaceType.toUpperCase(), info.linkSpeed]
        .filter(Boolean)
        .join(" · ")
    : loading
      ? "PROBING..."
      : "--";

  const adapterTooltip = info
    ? [info.interfaceName, info.adapterDescription, info.localIp ? `LAN ${info.localIp}` : null]
        .filter(Boolean)
        .join(" — ")
    : undefined;

  const ispLabel = info?.isp
    ? info.asn
      ? `${info.isp} (${info.asn})`
      : info.isp
    : loading
      ? "..."
      : "--";

  const dnsLabel =
    info?.dnsLookupMs !== null && info?.dnsLookupMs !== undefined
      ? `${info.dnsLookupMs.toFixed(1)} ms`
      : "--";

  const ipDisplay = info?.publicIp
    ? showIp
      ? info.publicIp
      : "•••.•••.•••.•••"
    : loading
      ? "..."
      : "--";

  return (
    <section className="net-strip" aria-label="Connection layer diagnostics">
      <div className="net-strip-items">
        <div className="net-item" title={adapterTooltip}>
          <span className="net-key">LINK</span>
          <span className="net-val">{linkLabel}</span>
        </div>

        <div className="net-item net-item-isp" title={info?.location ?? undefined}>
          <span className="net-key">ISP</span>
          <span className="net-val">{ispLabel}</span>
        </div>

        <div className="net-item">
          <span className="net-key">DNS</span>
          <span className="net-val">{dnsLabel}</span>
        </div>

        <div className="net-item">
          <span className="net-key">PUBLIC IP</span>
          <span className={`net-val ${!showIp && info?.publicIp ? "masked" : ""}`}>
            {ipDisplay}
          </span>
        </div>
      </div>

      <div className="net-strip-actions">
        <button
          type="button"
          className="net-btn"
          onClick={onToggleIp}
          disabled={!info?.publicIp}
          title="Toggle public IP visibility (also applies to copied reports)"
        >
          {showIp ? "HIDE IP" : "SHOW IP"}
        </button>
        <button
          type="button"
          className="net-btn"
          onClick={onRefresh}
          disabled={loading || isRunning}
          title="Re-probe local interface, DNS lookup, and ISP"
        >
          {loading ? "..." : "REFRESH"}
        </button>
      </div>
    </section>
  );
}
