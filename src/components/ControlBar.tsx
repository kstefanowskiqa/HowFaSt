import { EngineKind, ServerInfo, ThemeMode, ViewMode } from "../types/telemetry";

interface ControlBarProps {
  view: ViewMode;
  onViewChange: (view: ViewMode) => void;
  historyCount: number;
  engine: EngineKind;
  onEngineChange: (engine: EngineKind) => void;
  servers: ServerInfo[];
  selectedServerId: string;
  onServerChange: (id: string) => void;
  customServerUrl: string;
  onCustomServerUrlChange: (url: string) => void;
  loadingServers: boolean;
  onRefreshServers: () => void;
  durationSecs: number;
  onDurationChange: (secs: number) => void;
  streams: number;
  onStreamsChange: (streams: number) => void;
  theme: ThemeMode;
  onToggleTheme: () => void;
  isRunning: boolean;
  onStart: () => void;
  onAbort: () => void;
}

export function ControlBar({
  view,
  onViewChange,
  historyCount,
  engine,
  onEngineChange,
  servers,
  selectedServerId,
  onServerChange,
  customServerUrl,
  onCustomServerUrlChange,
  loadingServers,
  onRefreshServers,
  durationSecs,
  onDurationChange,
  streams,
  onStreamsChange,
  theme,
  onToggleTheme,
  isRunning,
  onStart,
  onAbort,
}: ControlBarProps) {
  const isCustomLibre =
    engine === "librespeed" && selectedServerId === "custom";

  return (
    <header className="control-bar">
      <div className="control-group">
        <div className="brand-mark">
          <span className="brand-title">HOWFAST</span>
          <span className="brand-version">v0.2</span>
        </div>

        <div className="segment-control" role="group" aria-label="View mode">
          <button
            type="button"
            className={`segment-btn ${view === "live" ? "active" : ""}`}
            onClick={() => onViewChange("live")}
          >
            LIVE
          </button>
          <button
            type="button"
            className={`segment-btn ${view === "history" ? "active" : ""}`}
            onClick={() => onViewChange("history")}
          >
            HISTORY{historyCount > 0 ? ` (${historyCount})` : ""}
          </button>
        </div>

        {view === "live" && (
          <>
            <div className="segment-control" role="group" aria-label="Engine">
              <button
                type="button"
                className={`segment-btn ${engine === "ndt7" ? "active" : ""}`}
                disabled={isRunning}
                onClick={() => onEngineChange("ndt7")}
              >
                NDT7
              </button>
              <button
                type="button"
                className={`segment-btn ${engine === "librespeed" ? "active" : ""}`}
                disabled={isRunning}
                onClick={() => onEngineChange("librespeed")}
              >
                LIBRE
              </button>
            </div>

            <select
              className={`control-select server-select ${isCustomLibre ? "compact" : ""}`}
              value={selectedServerId}
              disabled={isRunning || loadingServers}
              onChange={(e) => onServerChange(e.target.value)}
              aria-label="Test server"
            >
              <option value="auto">
                {loadingServers ? "SCANNING NODES..." : "AUTO — NEAREST"}
              </option>
              {engine === "librespeed" && (
                <option value="custom">CUSTOM URL...</option>
              )}
              {servers.map((srv) => {
                const pingLabel =
                  srv.pingMs !== null ? ` (${srv.pingMs.toFixed(1)} ms)` : "";
                return (
                  <option key={srv.id} value={srv.id}>
                    {srv.name} · {srv.location}
                    {pingLabel}
                  </option>
                );
              })}
            </select>

            {isCustomLibre ? (
              <input
                type="text"
                className="control-input"
                value={customServerUrl}
                disabled={isRunning}
                onChange={(e) => onCustomServerUrlChange(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter" && !isRunning) onStart();
                }}
                placeholder="http://192.168.1.10:8080"
                aria-label="Custom LibreSpeed URL"
                spellCheck={false}
              />
            ) : (
              <button
                type="button"
                className="tool-btn"
                disabled={isRunning || loadingServers}
                onClick={onRefreshServers}
                title="Rescan available servers"
              >
                SCAN
              </button>
            )}

            <select
              className="control-select"
              value={durationSecs}
              disabled={isRunning}
              onChange={(e) => onDurationChange(Number(e.target.value))}
              aria-label="Test duration"
              title="Duration per phase"
            >
              <option value={8}>8s</option>
              <option value={10}>10s</option>
              <option value={15}>15s</option>
            </select>

            {engine === "librespeed" && (
              <select
                className="control-select"
                value={streams}
                disabled={isRunning}
                onChange={(e) => onStreamsChange(Number(e.target.value))}
                aria-label="Parallel streams"
                title="Parallel HTTP streams"
              >
                <option value={4}>4 STR</option>
                <option value={6}>6 STR</option>
                <option value={8}>8 STR</option>
              </select>
            )}
          </>
        )}
      </div>

      <div className="control-group">
        <button
          type="button"
          className="tool-btn"
          onClick={onToggleTheme}
          title="Switch OLED Dark / White-Beige Light theme"
        >
          {theme === "oled" ? "OLED" : "BEIGE"}
        </button>

        <button
          type="button"
          className={`action-btn ${isRunning ? "abort" : ""}`}
          onClick={isRunning ? onAbort : onStart}
        >
          {isRunning ? "ABORT" : "START"}
        </button>
      </div>
    </header>
  );
}
