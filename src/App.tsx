import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useLayoutEffect, useState } from "react";
import { ControlBar } from "./components/ControlBar";
import { HistoryView } from "./components/HistoryView";
import { MetricsStrip } from "./components/MetricsStrip";
import { NetworkStrip } from "./components/NetworkStrip";
import { StatusFooter } from "./components/StatusFooter";
import { TelemetryPlots } from "./components/TelemetryPlots";
import { useHistory } from "./hooks/useHistory";
import { useSpeedtest } from "./hooks/useSpeedtest";
import { NetworkInfo, ThemeMode, ViewMode } from "./types/telemetry";

export default function App() {
  const [theme, setTheme] = useState<ThemeMode>(() => {
    const saved = localStorage.getItem("howfast-theme");
    return saved === "beige" ? "beige" : "oled";
  });

  const [view, setView] = useState<ViewMode>("live");
  const [networkInfo, setNetworkInfo] = useState<NetworkInfo | null>(null);
  const [loadingNetInfo, setLoadingNetInfo] = useState<boolean>(false);
  const [showIp, setShowIp] = useState<boolean>(false);

  useLayoutEffect(() => {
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
    const next: ThemeMode = theme === "oled" ? "beige" : "oled";
    document.documentElement.setAttribute("data-theme", next);
    localStorage.setItem("howfast-theme", next);
    setTheme(next);
  };

  const st = useSpeedtest();
  const hist = useHistory();

  const handleStart = () => {
    if (view !== "live") {
      setView("live");
    }
    st.startTest();
  };

  return (
    <div className={`app-shell ${view === "history" ? "history-mode" : ""}`}>
      <ControlBar
        view={view}
        onViewChange={setView}
        historyCount={hist.entries.length}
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
        onStart={handleStart}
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

      {view === "live" ? (
        <>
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
        </>
      ) : (
        <HistoryView
          entries={hist.entries}
          filter={hist.filter}
          onFilterChange={hist.setFilter}
          loading={hist.loading}
          error={hist.error}
          theme={theme}
          onDeleteEntry={hist.deleteEntry}
          onClearAll={hist.clearAll}
          onFetchCsv={hist.fetchCsv}
        />
      )}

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
