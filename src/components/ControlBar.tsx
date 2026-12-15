import { EngineKind, ServerInfo, ThemeMode } from "../types/telemetry";

interface ControlBarProps {
  engine: EngineKind;
  onEngineChange: (engine: EngineKind) => void;
  servers: ServerInfo[];
  selectedServerId: string;
  onServerChange: (id: string) => void;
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
  engine,
  onEngineChange,
  servers,
  selectedServerId,
  onServerChange,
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
  return (
    <header className="control-bar">
      <div className="control-group">
        <div className="brand-mark">
          <span className="brand-title">HOWFAST</span>
          <span className="brand-version">v0.1</span>
        </div>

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
            LIBRESPEED
          </button>
        </div>

        <select
          className="control-select server-select"
          value={selectedServerId}
          disabled={isRunning || loadingServers}
          onChange={(e) => onServerChange(e.target.value)}
          aria-label="Test server"
        >
          <option value="auto">
            {loadingServers ? "SCANNING NODES..." : "AUTO — NEAREST NODE"}
          </option>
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

        <button
          type="button"
          className="tool-btn"
          disabled={isRunning || loadingServers}
          onClick={onRefreshServers}
          title="Rescan available servers"
        >
          SCAN
        </button>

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
      </div>

      <div className="control-group">
        <button
          type="button"
          className="tool-btn"
          onClick={onToggleTheme}
          title="Switch OLED Dark / White-Beige Light theme"
        >
          {theme === "oled" ? "THEME: OLED" : "THEME: BEIGE"}
        </button>

        <button
          type="button"
          className={`action-btn ${isRunning ? "abort" : ""}`}
          onClick={isRunning ? onAbort : onStart}
        >
          {isRunning ? "ABORT" : "START TEST"}
        </button>
      </div>
    </header>
  );
}
