import { useEffect, useRef } from "react";
import {
  EngineKind,
  LiveTelemetryBuffer,
  SteadinessGrade,
  TestPhase,
  TestSummary,
} from "../types/telemetry";

interface MetricsStripProps {
  engine: EngineKind;
  phase: TestPhase;
  isRunning: boolean;
  summary: TestSummary | null;
  telemetryRef: { current: LiveTelemetryBuffer };
  resetToken: number;
}

function fmtMbps(val: number | null): string {
  if (val === null) return "--.--";
  if (val >= 1000) return val.toFixed(1);
  return val.toFixed(2);
}

function fmtMb(bytes: number): string {
  if (bytes <= 0) return "0.0 MB";
  return `${(bytes / 1_000_000).toFixed(1)} MB`;
}

function gradeTone(grade: SteadinessGrade | null): string {
  if (!grade) return "";
  if (grade === "A+" || grade === "A") return "good";
  if (grade === "B" || grade === "C") return "mid";
  return "bad";
}

function damp(current: number | null, target: number | null, alpha: number): number | null {
  if (target === null) return current;
  if (current === null) return target;
  const next = current + (target - current) * alpha;
  return Math.abs(target - next) < 0.02 ? target : next;
}

export function MetricsStrip({
  engine,
  phase,
  isRunning,
  summary,
  telemetryRef,
  resetToken,
}: MetricsStripProps) {
  const dlValRef = useRef<HTMLSpanElement>(null);
  const dlBytesRef = useRef<HTMLDivElement>(null);
  const ulValRef = useRef<HTMLSpanElement>(null);
  const ulBytesRef = useRef<HTMLDivElement>(null);
  const pingValRef = useRef<HTMLSpanElement>(null);
  const dlBloatRef = useRef<HTMLSpanElement>(null);
  const ulBloatRef = useRef<HTMLSpanElement>(null);
  const lossRef = useRef<HTMLSpanElement>(null);
  const retransRef = useRef<HTMLSpanElement>(null);

  const smoothStateRef = useRef<{
    dl: number | null;
    ul: number | null;
    ping: number | null;
  }>({ dl: null, ul: null, ping: null });

  // Reset smoothed numbers when a new test begins
  useEffect(() => {
    smoothStateRef.current = { dl: null, ul: null, ping: null };
  }, [resetToken]);

  useEffect(() => {
    let rafId: number | null = null;
    let lastTime = performance.now();

    const applyDom = () => {
      const buf = telemetryRef.current;
      const sm = smoothStateRef.current;

      const dlTarget = summary ? summary.downloadMbps : buf.liveDlMbps;
      const ulTarget = summary ? summary.uploadMbps : buf.liveUlMbps;
      const pingTarget = summary ? summary.idlePingMs : buf.idlePingBaseline;
      const dlBloat = summary ? summary.dlBloatMs : buf.liveDlBloat;
      const ulBloat = summary ? summary.ulBloatMs : buf.liveUlBloat;
      const lossPct = summary ? summary.probeLossPct : buf.liveLossPct;
      const retransPct = summary ? summary.tcpRetransPct : buf.liveRetransPct;

      if (dlValRef.current) {
        dlValRef.current.textContent = fmtMbps(sm.dl ?? dlTarget);
      }
      if (dlBytesRef.current) {
        dlBytesRef.current.textContent = `RX: ${fmtMb(buf.dlBytes)}`;
      }
      if (ulValRef.current) {
        ulValRef.current.textContent = fmtMbps(sm.ul ?? ulTarget);
      }
      if (ulBytesRef.current) {
        ulBytesRef.current.textContent = `TX: ${fmtMb(buf.ulBytes)}`;
      }
      if (pingValRef.current) {
        const pVal = sm.ping ?? pingTarget;
        pingValRef.current.textContent = pVal !== null ? pVal.toFixed(1) : "--.-";
      }
      if (dlBloatRef.current) {
        dlBloatRef.current.textContent =
          dlBloat !== null ? `DL +${dlBloat.toFixed(1)}ms` : "DL --";
        dlBloatRef.current.className =
          dlBloat !== null && dlBloat >= 60 ? "warn" : "";
      }
      if (ulBloatRef.current) {
        ulBloatRef.current.textContent =
          ulBloat !== null ? `UL +${ulBloat.toFixed(1)}ms` : "UL --";
        ulBloatRef.current.className =
          ulBloat !== null && ulBloat >= 60 ? "warn" : "";
      }
      if (lossRef.current) {
        lossRef.current.textContent =
          lossPct !== null ? `LOSS ${lossPct.toFixed(2)}%` : "LOSS --";
      }
      if (retransRef.current) {
        retransRef.current.textContent =
          engine === "ndt7"
            ? `RETRANS ${retransPct !== null ? `${retransPct.toFixed(2)}%` : "--"}`
            : "PROBES 10Hz";
      }
    };

    const tick = (now: number) => {
      const dt = Math.min(0.05, Math.max(0.001, (now - lastTime) / 1000));
      lastTime = now;
      const alpha = 1 - Math.exp(-dt * 14);

      const buf = telemetryRef.current;
      const sm = smoothStateRef.current;

      const dlTarget = summary ? summary.downloadMbps : buf.liveDlMbps;
      const ulTarget = summary ? summary.uploadMbps : buf.liveUlMbps;
      const pingTarget = summary ? summary.idlePingMs : buf.idlePingBaseline;

      sm.dl = damp(sm.dl, dlTarget, alpha);
      sm.ul = damp(sm.ul, ulTarget, alpha);
      sm.ping = damp(sm.ping, pingTarget, alpha);

      applyDom();

      const settled =
        !isRunning &&
        sm.dl === dlTarget &&
        sm.ul === ulTarget &&
        sm.ping === pingTarget;

      if (!settled) {
        rafId = window.requestAnimationFrame(tick);
      } else {
        rafId = null;
      }
    };

    if (isRunning || summary !== null) {
      rafId = window.requestAnimationFrame(tick);
    } else {
      applyDom();
    }

    return () => {
      if (rafId !== null) window.cancelAnimationFrame(rafId);
    };
  }, [isRunning, summary, engine, resetToken, telemetryRef]);

  const grade = summary?.grade ?? null;
  const jitter = summary ? summary.idleJitterMs : null;
  const buf = telemetryRef.current;
  const initDl = summary ? summary.downloadMbps : buf.liveDlMbps;
  const initUl = summary ? summary.uploadMbps : buf.liveUlMbps;
  const initPing = summary ? summary.idlePingMs : buf.idlePingBaseline;
  const initDlBloat = summary ? summary.dlBloatMs : buf.liveDlBloat;
  const initUlBloat = summary ? summary.ulBloatMs : buf.liveUlBloat;
  const initLoss = summary ? summary.probeLossPct : buf.liveLossPct;
  const initRetrans = summary ? summary.tcpRetransPct : buf.liveRetransPct;

  return (
    <section className="metrics-strip" aria-label="Live telemetry metrics">
      <div className="metric-cell">
        <div className="metric-label">
          <span>DOWNLOAD</span>
          <span>{phase === "download" ? "ACTIVE" : ""}</span>
        </div>
        <div className="metric-value-row">
          <span className="metric-number dl" ref={dlValRef}>
            {fmtMbps(initDl)}
          </span>
          <span className="metric-unit">Mbps</span>
        </div>
        <div className="metric-sub" ref={dlBytesRef}>
          RX: {fmtMb(buf.dlBytes)}
        </div>
      </div>

      <div className="metric-cell">
        <div className="metric-label">
          <span>UPLOAD</span>
          <span>{phase === "upload" ? "ACTIVE" : ""}</span>
        </div>
        <div className="metric-value-row">
          <span className="metric-number ul" ref={ulValRef}>
            {fmtMbps(initUl)}
          </span>
          <span className="metric-unit">Mbps</span>
        </div>
        <div className="metric-sub" ref={ulBytesRef}>
          TX: {fmtMb(buf.ulBytes)}
        </div>
      </div>

      <div className="metric-cell">
        <div className="metric-label">
          <span>IDLE PING / BLOAT</span>
          <span>{jitter !== null ? `JIT ${jitter.toFixed(1)} ms` : ""}</span>
        </div>
        <div className="metric-value-row">
          <span className="metric-number" ref={pingValRef}>
            {initPing !== null ? initPing.toFixed(1) : "--.-"}
          </span>
          <span className="metric-unit">ms</span>
        </div>
        <div className="metric-sub">
          <span
            ref={dlBloatRef}
            className={initDlBloat !== null && initDlBloat >= 60 ? "warn" : ""}
          >
            {initDlBloat !== null ? `DL +${initDlBloat.toFixed(1)}ms` : "DL --"}
          </span>
          {" · "}
          <span
            ref={ulBloatRef}
            className={initUlBloat !== null && initUlBloat >= 60 ? "warn" : ""}
          >
            {initUlBloat !== null ? `UL +${initUlBloat.toFixed(1)}ms` : "UL --"}
          </span>
        </div>
      </div>

      <div className="metric-cell">
        <div className="metric-label">
          <span>STEADINESS</span>
          <span>{engine === "ndt7" ? "SINGLE-TCP" : "MULTI-HTTP"}</span>
        </div>
        <div className="grade-row">
          <div className={`grade-badge ${gradeTone(grade)}`}>{grade ?? "--"}</div>
          <div className="grade-stats">
            <span ref={lossRef}>
              {initLoss !== null ? `LOSS ${initLoss.toFixed(2)}%` : "LOSS --"}
            </span>
            <span ref={retransRef}>
              {engine === "ndt7"
                ? `RETRANS ${initRetrans !== null ? `${initRetrans.toFixed(2)}%` : "--"}`
                : "PROBES 10Hz"}
            </span>
          </div>
        </div>
      </div>
    </section>
  );
}
