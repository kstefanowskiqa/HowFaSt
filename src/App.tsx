import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useState } from "react";
import { ControlBar } from "./components/ControlBar";
import { MetricsStrip } from "./components/MetricsStrip";
import { NetworkStrip } from "./components/NetworkStrip";
import { StatusFooter } from "./components/StatusFooter";
import { TelemetryPlots } from "./components/TelemetryPlots";
import { useSpeedtest } from "./hooks/useSpeedtest";
import { NetworkInfo, ThemeMode } from "./types/telemetry";

export default function App() {
  const [theme, setTheme] = useState<ThemeMode>(() => {
    const saved = localStorage.getItem("howfast-theme");
    return saved === "beige" ? "beige" : "oled";
  });

  const [networkInfo, setNetworkInfo] = useState<NetworkInfo | null>(null);
  const [loadingNetInfo, setLoadingNetInfo] = useState<boolean>(false);
  const [showIp, setShowIp] = useState<boolean>(false);

  useEffect(() => {
    document.documentElement.setAttribute("data-theme", theme);
    localStorage.setItem("howfast-theme", theme);
  }, [theme]);

  const refreshNetworkInfo = useCallback(async () => {
    setLoadingNetInfo(true);
    try {
      const info = await invoke<NetworkInfo>("get_network_info");
      setNetworkInfo(info);
    } catch {
      // Keep previous info on transient failure
    } finally {
      setLoadingNetInfo(false);
    }
  }, []);

  useEffect(() => {
    refreshNetworkInfo();
  }, [refreshNetworkInfo]);

  const toggleTheme = () => {
    setTheme((prev) => (prev === "oled" ? "beige" : "oled"));
  };

  const st = useSpeedtest();

  return (
    <div className="app-shell">
      <ControlBar
        engine={st.engine}
        onEngineChange={st.setEngine}
        servers={st.servers}
        selectedServerId={st.selectedServerId}
        onServerChange={st.setSelectedServerId}
        customServerUrl={st.customServerUrl}
        onCustomServerUrlChange={st.setCustomServerUrl}
        loadingServers={st.loadingServers}
        onRefreshServers={() => st.refreshServers(st.engine)}
        durationSecs={st.durationSecs}
        onDurationChange={st.setDurationSecs}
        streams={st.streams}
        onStreamsChange={st.setStreams}
        theme={theme}
        onToggleTheme={toggleTheme}
        isRunning={st.isRunning}
        onStart={st.startTest}
        onAbort={st.abortTest}
      />

      <NetworkStrip
        info={networkInfo}
        loading={loadingNetInfo}
        showIp={showIp}
        onToggleIp={() => setShowIp((v) => !v)}
        onRefresh={refreshNetworkInfo}
        isRunning={st.isRunning}
      />

      <MetricsStrip
        engine={st.engine}
        phase={st.phase}
        isRunning={st.isRunning}
        summary={st.summary}
        telemetryRef={st.telemetryRef}
        resetToken={st.resetToken}
      />

      <TelemetryPlots
        telemetryRef={st.telemetryRef}
        isRunning={st.isRunning}
        theme={theme}
        resetToken={st.resetToken}
        expectedDurationMs={st.expectedDurationMs}
      />

      <StatusFooter
        phase={st.phase}
        isRunning={st.isRunning}
        statusMessage={st.statusMessage}
        activeServer={st.activeServer}
        summary={st.summary}
        networkInfo={networkInfo}
        showIp={showIp}
      />
    </div>
  );
}
