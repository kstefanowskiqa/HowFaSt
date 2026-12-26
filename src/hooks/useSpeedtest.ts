import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useCallback, useEffect, useRef, useState } from "react";
import {
  EngineKind,
  LiveTelemetryBuffer,
  ServerInfo,
  SpeedtestConfig,
  TelemetryEvent,
  TestPhase,
  TestSummary,
} from "../types/telemetry";

function createEmptyBuffer(): LiveTelemetryBuffer {
  return {
    dlPoints: [],
    ulPoints: [],
    latencyPoints: [],
    idleRtts: [],
    dlRtts: [],
    ulRtts: [],
    lostProbes: 0,
    idlePingBaseline: null,
    liveDlMbps: null,
    liveUlMbps: null,
    dlBytes: 0,
    ulBytes: 0,
    liveDlBloat: null,
    liveUlBloat: null,
    liveLossPct: null,
    liveRetransPct: null,
    dlStartMs: null,
    ulStartMs: null,
    latestElapsedMs: 0,
    latestSpeedMbps: null,
    latestLatency: null,
  };
}

function median(values: number[]): number | null {
  if (values.length === 0) return null;
  const sorted = [...values].sort((a, b) => a - b);
  const mid = Math.floor(sorted.length / 2);
  return sorted.length % 2 === 0
    ? (sorted[mid - 1] + sorted[mid]) / 2
    : sorted[mid];
}

export function useSpeedtest() {
  const [engine, setEngine] = useState<EngineKind>("ndt7");
  const [durationSecs, setDurationSecs] = useState<number>(8);
  const [streams, setStreams] = useState<number>(6);
  const [servers, setServers] = useState<ServerInfo[]>([]);
  const [selectedServerId, setSelectedServerId] = useState<string>("auto");
  const [customServerUrl, setCustomServerUrl] = useState<string>(() => {
    return localStorage.getItem("howfast-custom-url") ?? "";
  });
  const [loadingServers, setLoadingServers] = useState<boolean>(false);

  const [phase, setPhase] = useState<TestPhase>("idle");
  const [statusMessage, setStatusMessage] = useState<string>("Ready.");
  const [activeServer, setActiveServer] = useState<ServerInfo | null>(null);
  const [summary, setSummary] = useState<TestSummary | null>(null);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);
  const [resetToken, setResetToken] = useState<number>(0);

  const telemetryRef = useRef<LiveTelemetryBuffer>(createEmptyBuffer());

  useEffect(() => {
    localStorage.setItem("howfast-custom-url", customServerUrl);
  }, [customServerUrl]);

  const isRunning =
    phase === "discovering" ||
    phase === "idleLatency" ||
    phase === "download" ||
    phase === "upload";

  const expectedDurationMs = 2400 + durationSecs * 2000 + 800;

  const refreshServers = useCallback(async (targetEngine: EngineKind) => {
    setLoadingServers(true);
    try {
      const list = await invoke<ServerInfo[]>("list_servers", {
        engine: targetEngine,
      });
      setServers(list);
      setSelectedServerId((prev) =>
        targetEngine === "librespeed" && prev === "custom" ? "custom" : "auto"
      );
    } catch (err) {
      setServers([]);
      setStatusMessage(`Node scan failed: ${String(err)}`);
    } finally {
      setLoadingServers(false);
    }
  }, []);

  useEffect(() => {
    refreshServers(engine);
  }, [engine, refreshServers]);

  useEffect(() => {
    const unlistenTelemetry = listen<TelemetryEvent>(
      "howfast://telemetry",
      (event) => {
        const payload = event.payload;
        const buf = telemetryRef.current;

        switch (payload.type) {
          case "phaseChanged":
            setPhase(payload.data.phase);
            setStatusMessage(payload.data.message);
            break;

          case "serverSelected":
            setActiveServer(payload.data);
            break;

          case "throughputSample": {
            const pt = payload.data;
            if (pt.phase === "download") {
              if (buf.dlStartMs === null) buf.dlStartMs = pt.elapsedMs;
              buf.dlPoints.push(pt);
              buf.liveDlMbps = pt.mbps;
              buf.dlBytes = pt.bytesTotal;
            } else {
              if (buf.ulStartMs === null) buf.ulStartMs = pt.elapsedMs;
              buf.ulPoints.push(pt);
              buf.liveUlMbps = pt.mbps;
              buf.ulBytes = pt.bytesTotal;
            }
            buf.latestSpeedMbps = pt.mbps;
            if (pt.elapsedMs > buf.latestElapsedMs) {
              buf.latestElapsedMs = pt.elapsedMs;
            }
            break;
          }

          case "latencySample": {
            const pt = payload.data;
            buf.latencyPoints.push(pt);
            buf.latestLatency = pt;
            if (pt.elapsedMs > buf.latestElapsedMs) {
              buf.latestElapsedMs = pt.elapsedMs;
            }

            if (pt.timedOut || pt.rttMs === null) {
              buf.lostProbes += 1;
            } else {
              if (pt.phase === "idleLatency") {
                buf.idleRtts.push(pt.rttMs);
                buf.idlePingBaseline = median(buf.idleRtts);
              } else if (pt.phase === "download") {
                buf.dlRtts.push(pt.rttMs);
                if (buf.idlePingBaseline !== null) {
                  const dlMed = median(buf.dlRtts);
                  if (dlMed !== null) {
                    buf.liveDlBloat = Math.max(0, dlMed - buf.idlePingBaseline);
                  }
                }
              } else if (pt.phase === "upload") {
                buf.ulRtts.push(pt.rttMs);
                if (buf.idlePingBaseline !== null) {
                  const ulMed = median(buf.ulRtts);
                  if (ulMed !== null) {
                    buf.liveUlBloat = Math.max(0, ulMed - buf.idlePingBaseline);
                  }
                }
              }
            }

            buf.liveLossPct =
              buf.latencyPoints.length > 0
                ? (buf.lostProbes / buf.latencyPoints.length) * 100
                : 0;
            break;
          }

          case "tcpStats":
            if (payload.data.retransRatePct !== null) {
              buf.liveRetransPct = payload.data.retransRatePct;
            }
            break;

          case "completed": {
            const s = payload.data;
            buf.idlePingBaseline = s.idlePingMs;
            buf.liveDlMbps = s.downloadMbps;
            buf.liveUlMbps = s.uploadMbps;
            buf.liveDlBloat = s.dlBloatMs;
            buf.liveUlBloat = s.ulBloatMs;
            buf.liveLossPct = s.probeLossPct;
            buf.liveRetransPct = s.tcpRetransPct;
            setSummary(s);
            setPhase("completed");
            setStatusMessage("Measurement complete.");
            break;
          }
        }
      }
    );

    const unlistenError = listen<string>("howfast://error", (event) => {
      setErrorMessage(event.payload);
      setPhase("error");
      setStatusMessage(`Error: ${event.payload}`);
    });

    return () => {
      unlistenTelemetry.then((fn) => fn());
      unlistenError.then((fn) => fn());
    };
  }, []);

  const startTest = useCallback(async () => {
    const isCustomLibre =
      engine === "librespeed" && selectedServerId === "custom";
    const trimmedCustom = customServerUrl.trim();

    if (isCustomLibre && !trimmedCustom) {
      setErrorMessage("Enter a custom LibreSpeed server URL first.");
      setPhase("error");
      setStatusMessage("Error: Custom LibreSpeed URL is empty.");
      return;
    }

    telemetryRef.current = createEmptyBuffer();
    setResetToken((t) => t + 1);
    setErrorMessage(null);
    setSummary(null);
    setActiveServer(null);
    setPhase("discovering");
    setStatusMessage("Initializing test engine...");

    const picked =
      isCustomLibre || selectedServerId === "auto"
        ? null
        : servers.find((s) => s.id === selectedServerId) ?? null;

    const config: SpeedtestConfig = {
      engine,
      durationSecs,
      streams,
      probeIntervalMs: 100,
      customServerUrl: isCustomLibre ? trimmedCustom : null,
      selectedServer: picked,
    };

    try {
      await invoke("start_speedtest", { config });
    } catch (err) {
      setErrorMessage(String(err));
      setPhase("error");
      setStatusMessage(`Failed to start: ${String(err)}`);
    }
  }, [engine, durationSecs, streams, selectedServerId, customServerUrl, servers]);

  const abortTest = useCallback(async () => {
    setStatusMessage("Aborting...");
    try {
      await invoke("abort_speedtest");
    } catch {
      // Ignore if already finished
    }
  }, []);

  return {
    engine,
    setEngine,
    durationSecs,
    setDurationSecs,
    streams,
    setStreams,
    servers,
    selectedServerId,
    setSelectedServerId,
    customServerUrl,
    setCustomServerUrl,
    loadingServers,
    refreshServers,
    phase,
    isRunning,
    statusMessage,
    errorMessage,
    activeServer,
    summary,
    telemetryRef,
    resetToken,
    expectedDurationMs,
    startTest,
    abortTest,
  };
}
