export type EngineKind = "ndt7" | "librespeed";

export type ThemeMode = "oled" | "beige";

export type TestPhase =
  | "idle"
  | "discovering"
  | "idleLatency"
  | "download"
  | "upload"
  | "completed"
  | "aborted"
  | "error";

export type SteadinessGrade = "A+" | "A" | "B" | "C" | "D" | "F";

export interface ServerInfo {
  id: string;
  name: string;
  location: string;
  host: string;
  engine: EngineKind;
  pingMs: number | null;
  dlUrl: string;
  ulUrl: string;
  pingUrl: string | null;
}

export interface TcpStats {
  retransRatePct: number | null;
  minRttMs: number | null;
  rttMs: number | null;
  bytesRetrans: number | null;
  bytesSent: number | null;
}

export interface TestSummary {
  engine: EngineKind;
  server: ServerInfo;
  downloadMbps: number;
  uploadMbps: number;
  idlePingMs: number;
  idleJitterMs: number;
  dlLoadedPingMs: number | null;
  ulLoadedPingMs: number | null;
  dlBloatMs: number;
  ulBloatMs: number;
  probeLossPct: number;
  tcpRetransPct: number | null;
  grade: SteadinessGrade;
}

export interface ThroughputPoint {
  phase: "download" | "upload";
  elapsedMs: number;
  mbps: number;
  bytesTotal: number;
}

export interface LatencyPoint {
  phase: TestPhase;
  elapsedMs: number;
  rttMs: number | null;
  timedOut: boolean;
}

export interface LiveTelemetryBuffer {
  dlPoints: ThroughputPoint[];
  ulPoints: ThroughputPoint[];
  latencyPoints: LatencyPoint[];
  idleRtts: number[];
  dlRtts: number[];
  ulRtts: number[];
  lostProbes: number;
  idlePingBaseline: number | null;
  liveDlMbps: number | null;
  liveUlMbps: number | null;
  dlBytes: number;
  ulBytes: number;
  liveDlBloat: number | null;
  liveUlBloat: number | null;
  liveLossPct: number | null;
  liveRetransPct: number | null;
  dlStartMs: number | null;
  ulStartMs: number | null;
  latestElapsedMs: number;
  latestSpeedMbps: number | null;
  latestLatency: LatencyPoint | null;
}

export interface SpeedtestConfig {
  engine: EngineKind;
  durationSecs: number;
  streams: number;
  probeIntervalMs: number;
  customServerUrl: string | null;
  selectedServer: ServerInfo | null;
}

export type TelemetryEvent =
  | {
      type: "phaseChanged";
      data: { phase: TestPhase; message: string };
    }
  | {
      type: "serverSelected";
      data: ServerInfo;
    }
  | {
      type: "throughputSample";
      data: {
        phase: "download" | "upload";
        elapsedMs: number;
        mbps: number;
        bytesTotal: number;
      };
    }
  | {
      type: "latencySample";
      data: {
        phase: TestPhase;
        elapsedMs: number;
        rttMs: number | null;
        timedOut: boolean;
      };
    }
  | {
      type: "tcpStats";
      data: TcpStats;
    }
  | {
      type: "completed";
      data: TestSummary;
    };

export interface NetworkInfo {
  interfaceType: string;
  interfaceName: string | null;
  adapterDescription: string | null;
  linkSpeed: string | null;
  localIp: string | null;
  publicIp: string | null;
  isp: string | null;
  asn: string | null;
  location: string | null;
  dnsLookupMs: number | null;
}

export type ViewMode = "live" | "history";

export type HistoryFilter = "all" | EngineKind;

export interface HistoryEntry {
  id: number;
  timestamp: string;
  engine: EngineKind;
  serverName: string;
  serverLocation: string;
  downloadMbps: number;
  uploadMbps: number;
  idlePingMs: number;
  idleJitterMs: number;
  dlLoadedPingMs: number | null;
  ulLoadedPingMs: number | null;
  dlBloatMs: number;
  ulBloatMs: number;
  probeLossPct: number;
  tcpRetransPct: number | null;
  grade: SteadinessGrade;
  interfaceType: string | null;
  linkSpeed: string | null;
  isp: string | null;
  asn: string | null;
  dnsLookupMs: number | null;
}
