import { useEffect, useRef } from "react";
import {
  LiveTelemetryBuffer,
  ThemeMode,
  ThroughputPoint,
} from "../types/telemetry";

interface TelemetryPlotsProps {
  telemetryRef: { current: LiveTelemetryBuffer };
  isRunning: boolean;
  theme: ThemeMode;
  resetToken: number;
  expectedDurationMs: number;
}

interface Palette {
  bgRoot: string;
  gridColor: string;
  baselineColor: string;
  textMuted: string;
  dlColor: string;
  ulColor: string;
  dlFill: string;
  ulFill: string;
  latColor: string;
  warnColor: string;
}

interface CanvasMetrics {
  w: number;
  h: number;
  dpr: number;
}

function readPalette(): Palette {
  const s = getComputedStyle(document.documentElement);
  const v = (name: string) => s.getPropertyValue(name).trim();
  return {
    bgRoot: v("--bg-root"),
    gridColor: v("--plot-grid"),
    baselineColor: v("--plot-baseline"),
    textMuted: v("--text-muted"),
    dlColor: v("--accent-dl"),
    ulColor: v("--accent-ul"),
    dlFill: v("--plot-dl-fill"),
    ulFill: v("--plot-ul-fill"),
    latColor: v("--accent-lat"),
    warnColor: v("--accent-warn"),
  };
}

function pickScaleCeil(maxVal: number, steps: number[]): number {
  for (const s of steps) {
    if (maxVal <= s * 0.9) return s;
  }
  return Math.ceil(maxVal / 500) * 500;
}

function syncCanvasSize(
  wrap: HTMLDivElement | null,
  canvas: HTMLCanvasElement | null,
  metrics: CanvasMetrics
): boolean {
  if (!wrap || !canvas) return false;
  const rect = wrap.getBoundingClientRect();
  const dpr = window.devicePixelRatio || 1;
  const w = Math.max(1, Math.floor(rect.width));
  const h = Math.max(1, Math.floor(rect.height));

  if (w !== metrics.w || h !== metrics.h || dpr !== metrics.dpr) {
    metrics.w = w;
    metrics.h = h;
    metrics.dpr = dpr;
    canvas.width = Math.max(1, Math.floor(w * dpr));
    canvas.height = Math.max(1, Math.floor(h * dpr));
    return true;
  }
  return false;
}

function drawSmoothSeries(
  ctx: CanvasRenderingContext2D,
  pts: ThroughputPoint[],
  padL: number,
  padT: number,
  plotW: number,
  plotH: number,
  maxTimeMs: number,
  yMax: number,
  stroke: string,
  fill: string,
  showHead: boolean
) {
  if (pts.length === 0) return;

  const toX = (ms: number) => padL + Math.min(1, ms / maxTimeMs) * plotW;
  const toY = (mbps: number) =>
    padT + plotH - Math.min(1, Math.max(0, mbps) / yMax) * plotH;

  ctx.save();
  ctx.lineJoin = "round";
  ctx.lineCap = "round";
  ctx.beginPath();

  const x0 = toX(pts[0].elapsedMs);
  const y0 = toY(pts[0].mbps);
  ctx.moveTo(x0, y0);

  if (pts.length === 2) {
    ctx.lineTo(toX(pts[1].elapsedMs), toY(pts[1].mbps));
  } else if (pts.length > 2) {
    for (let i = 1; i < pts.length - 1; i++) {
      const xc = toX(pts[i].elapsedMs);
      const yc = toY(pts[i].mbps);
      const xn = toX(pts[i + 1].elapsedMs);
      const yn = toY(pts[i + 1].mbps);
      ctx.quadraticCurveTo(xc, yc, (xc + xn) * 0.5, (yc + yn) * 0.5);
    }
    const last = pts[pts.length - 1];
    ctx.lineTo(toX(last.elapsedMs), toY(last.mbps));
  }

  ctx.strokeStyle = stroke;
  ctx.lineWidth = 1.75;
  ctx.stroke();

  if (pts.length >= 2) {
    const last = pts[pts.length - 1];
    ctx.lineTo(toX(last.elapsedMs), padT + plotH);
    ctx.lineTo(x0, padT + plotH);
    ctx.closePath();
    ctx.fillStyle = fill;
    ctx.fill();
  }

  if (showHead) {
    const last = pts[pts.length - 1];
    const lx = toX(last.elapsedMs);
    const ly = toY(last.mbps);
    ctx.fillStyle = stroke;
    ctx.fillRect(lx - 2.5, ly - 2.5, 5, 5);
  }
  ctx.restore();
}

export function TelemetryPlots({
  telemetryRef,
  isRunning,
  theme,
  resetToken,
  expectedDurationMs,
}: TelemetryPlotsProps) {
  const speedWrapRef = useRef<HTMLDivElement>(null);
  const speedCanvasRef = useRef<HTMLCanvasElement>(null);
  const latWrapRef = useRef<HTMLDivElement>(null);
  const latCanvasRef = useRef<HTMLCanvasElement>(null);

  const liveSpeedRef = useRef<HTMLSpanElement>(null);
  const liveLatRef = useRef<HTMLSpanElement>(null);

  const paletteRef = useRef<Palette | null>(null);
  const speedSizeRef = useRef<CanvasMetrics>({ w: 0, h: 0, dpr: 1 });
  const latSizeRef = useRef<CanvasMetrics>({ w: 0, h: 0, dpr: 1 });

  const animRef = useRef({
    speedYMax: 100,
    latYMax: 50,
    maxTimeMs: expectedDurationMs,
  });

  const isRunningRef = useRef(isRunning);
  isRunningRef.current = isRunning;

  const expectedRef = useRef(expectedDurationMs);
  expectedRef.current = expectedDurationMs;

  const rafIdRef = useRef<number | null>(null);
  const kickLoopRef = useRef<() => void>(() => {});

  // Reset Y/X scales cleanly on new test
  useEffect(() => {
    animRef.current = {
      speedYMax: 100,
      latYMax: 50,
      maxTimeMs: expectedDurationMs,
    };
    kickLoopRef.current();
  }, [resetToken, expectedDurationMs]);

  // Refresh cached CSS variables only on theme change
  useEffect(() => {
    paletteRef.current = readPalette();
    kickLoopRef.current();
  }, [theme]);

  // Core 60-144Hz animation & render loop (decoupled from React)
  useEffect(() => {
    paletteRef.current = readPalette();
    let lastTime = performance.now();

    const drawGrid = (
      ctx: CanvasRenderingContext2D,
      w: number,
      padL: number,
      padR: number,
      padT: number,
      plotW: number,
      plotH: number,
      yMax: number,
      maxTimeMs: number,
      p: Palette
    ) => {
      ctx.font = '10px "JetBrains Mono", "Consolas", monospace';
      ctx.lineWidth = 1;

      // Horizontal ticks
      ctx.textAlign = "right";
      ctx.textBaseline = "middle";
      const yTicks = 4;
      for (let i = 0; i <= yTicks; i++) {
        const val = (yMax / yTicks) * i;
        const y = Math.round(padT + plotH - (val / yMax) * plotH) + 0.5;
        ctx.strokeStyle = p.gridColor;
        ctx.beginPath();
        ctx.moveTo(padL, y);
        ctx.lineTo(w - padR, y);
        ctx.stroke();

        ctx.fillStyle = p.textMuted;
        ctx.fillText(Math.round(val).toString(), padL - 8, y);
      }

      // Vertical time ticks
      ctx.textAlign = "center";
      ctx.textBaseline = "top";
      const stepSec = maxTimeMs > 26000 ? 10 : 5;
      for (let s = 0; s * 1000 <= maxTimeMs; s += stepSec) {
        const x = Math.round(padL + ((s * 1000) / maxTimeMs) * plotW) + 0.5;
        ctx.strokeStyle = p.gridColor;
        ctx.beginPath();
        ctx.moveTo(x, padT);
        ctx.lineTo(x, padT + plotH);
        ctx.stroke();

        ctx.fillStyle = p.textMuted;
        ctx.fillText(`${s}s`, x, padT + plotH + 6);
      }
    };

    const drawPhaseMarkers = (
      ctx: CanvasRenderingContext2D,
      dlStartMs: number | null,
      ulStartMs: number | null,
      padL: number,
      padT: number,
      plotW: number,
      plotH: number,
      maxTimeMs: number,
      p: Palette
    ) => {
      const drawMark = (ms: number | null, label: string) => {
        if (ms === null || ms <= 0 || ms > maxTimeMs) return;
        const x = Math.round(padL + (ms / maxTimeMs) * plotW) + 0.5;
        ctx.save();
        ctx.setLineDash([2, 3]);
        ctx.strokeStyle = p.baselineColor;
        ctx.lineWidth = 1;
        ctx.beginPath();
        ctx.moveTo(x, padT);
        ctx.lineTo(x, padT + plotH);
        ctx.stroke();
        ctx.fillStyle = p.textMuted;
        ctx.font = '9px "JetBrains Mono", "Consolas", monospace';
        ctx.textAlign = "left";
        ctx.textBaseline = "top";
        ctx.fillText(label, x + 4, padT + 2);
        ctx.restore();
      };

      drawMark(dlStartMs, "DL");
      drawMark(ulStartMs, "UL");
    };

    const renderFrame = (now: number) => {
      const dt = Math.min(0.05, Math.max(0.001, (now - lastTime) / 1000));
      lastTime = now;

      const p = paletteRef.current ?? readPalette();
      const buf = telemetryRef.current;
      const anim = animRef.current;

      // Compute smooth target scales
      let maxMbps = 0;
      for (let i = 0; i < buf.dlPoints.length; i++) {
        if (buf.dlPoints[i].mbps > maxMbps) maxMbps = buf.dlPoints[i].mbps;
      }
      for (let i = 0; i < buf.ulPoints.length; i++) {
        if (buf.ulPoints[i].mbps > maxMbps) maxMbps = buf.ulPoints[i].mbps;
      }
      const targetSpeedY = pickScaleCeil(maxMbps, [50, 100, 250, 500, 1000, 1500, 2500]);

      let maxRtt = 0;
      for (let i = 0; i < buf.latencyPoints.length; i++) {
        const r = buf.latencyPoints[i].rttMs;
        if (r !== null && r > maxRtt) maxRtt = r;
      }
      const targetLatY = pickScaleCeil(maxRtt, [25, 50, 100, 200, 400, 800, 1500]);

      const baseSpan = expectedRef.current;
      const targetMaxTime =
        buf.latestElapsedMs > baseSpan * 0.96
          ? buf.latestElapsedMs * 1.05
          : baseSpan;

      const scaleAlpha = 1 - Math.exp(-dt * 9);
      anim.speedYMax += (targetSpeedY - anim.speedYMax) * scaleAlpha;
      anim.latYMax += (targetLatY - anim.latYMax) * scaleAlpha;
      anim.maxTimeMs += (targetMaxTime - anim.maxTimeMs) * scaleAlpha;

      if (Math.abs(targetSpeedY - anim.speedYMax) < 0.4) anim.speedYMax = targetSpeedY;
      if (Math.abs(targetLatY - anim.latYMax) < 0.3) anim.latYMax = targetLatY;
      if (Math.abs(targetMaxTime - anim.maxTimeMs) < 10) anim.maxTimeMs = targetMaxTime;

      const padL = 48;
      const padR = 16;
      const padT = 14;
      const padB = 22;

      // 1. Speed Canvas
      syncCanvasSize(speedWrapRef.current, speedCanvasRef.current, speedSizeRef.current);
      if (speedCanvasRef.current && speedSizeRef.current.w > 0) {
        const ctx = speedCanvasRef.current.getContext("2d", { alpha: false });
        if (ctx) {
          const { w, h, dpr } = speedSizeRef.current;
          const plotW = Math.max(1, w - padL - padR);
          const plotH = Math.max(1, h - padT - padB);

          ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
          ctx.fillStyle = p.bgRoot;
          ctx.fillRect(0, 0, w, h);

          drawGrid(ctx, w, padL, padR, padT, plotW, plotH, anim.speedYMax, anim.maxTimeMs, p);
          drawPhaseMarkers(
            ctx,
            buf.dlStartMs,
            buf.ulStartMs,
            padL,
            padT,
            plotW,
            plotH,
            anim.maxTimeMs,
            p
          );

          const dlActive = isRunningRef.current && buf.ulPoints.length === 0;
          const ulActive = isRunningRef.current && buf.ulPoints.length > 0;

          drawSmoothSeries(
            ctx,
            buf.dlPoints,
            padL,
            padT,
            plotW,
            plotH,
            anim.maxTimeMs,
            anim.speedYMax,
            p.dlColor,
            p.dlFill,
            dlActive
          );
          drawSmoothSeries(
            ctx,
            buf.ulPoints,
            padL,
            padT,
            plotW,
            plotH,
            anim.maxTimeMs,
            anim.speedYMax,
            p.ulColor,
            p.ulFill,
            ulActive
          );
        }
      }

      // 2. Latency Canvas
      syncCanvasSize(latWrapRef.current, latCanvasRef.current, latSizeRef.current);
      if (latCanvasRef.current && latSizeRef.current.w > 0) {
        const ctx = latCanvasRef.current.getContext("2d", { alpha: false });
        if (ctx) {
          const { w, h, dpr } = latSizeRef.current;
          const plotW = Math.max(1, w - padL - padR);
          const plotH = Math.max(1, h - padT - padB);

          ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
          ctx.fillStyle = p.bgRoot;
          ctx.fillRect(0, 0, w, h);

          drawGrid(ctx, w, padL, padR, padT, plotW, plotH, anim.latYMax, anim.maxTimeMs, p);
          drawPhaseMarkers(
            ctx,
            buf.dlStartMs,
            buf.ulStartMs,
            padL,
            padT,
            plotW,
            plotH,
            anim.maxTimeMs,
            p
          );

          // Dashed Idle Baseline
          const baseline = buf.idlePingBaseline;
          if (baseline !== null && baseline > 0) {
            const by =
              Math.round(
                padT + plotH - Math.min(1, baseline / anim.latYMax) * plotH
              ) + 0.5;
            ctx.save();
            ctx.setLineDash([4, 4]);
            ctx.strokeStyle = p.baselineColor;
            ctx.lineWidth = 1;
            ctx.beginPath();
            ctx.moveTo(padL, by);
            ctx.lineTo(w - padR, by);
            ctx.stroke();
            ctx.restore();
          }

          // RTT segments
          const spikeThreshold = baseline !== null ? baseline + 30 : 80;
          let prevX: number | null = null;
          let prevY: number | null = null;
          ctx.lineCap = "round";
          ctx.lineJoin = "round";

          for (let i = 0; i < buf.latencyPoints.length; i++) {
            const pt = buf.latencyPoints[i];
            const x = padL + Math.min(1, pt.elapsedMs / anim.maxTimeMs) * plotW;

            if (pt.timedOut || pt.rttMs === null) {
              ctx.strokeStyle = p.warnColor;
              ctx.lineWidth = 1.5;
              ctx.beginPath();
              ctx.moveTo(x, padT);
              ctx.lineTo(x, padT + plotH);
              ctx.stroke();
              prevX = null;
              prevY = null;
              continue;
            }

            const y = padT + plotH - Math.min(1, pt.rttMs / anim.latYMax) * plotH;
            if (prevX !== null && prevY !== null) {
              ctx.strokeStyle = pt.rttMs >= spikeThreshold ? p.warnColor : p.latColor;
              ctx.lineWidth = 1.5;
              ctx.beginPath();
              ctx.moveTo(prevX, prevY);
              ctx.lineTo(x, y);
              ctx.stroke();
            }
            prevX = x;
            prevY = y;
          }

          if (isRunningRef.current && prevX !== null && prevY !== null) {
            ctx.fillStyle = p.latColor;
            ctx.fillRect(prevX - 2, prevY - 2, 4, 4);
          }
        }
      }

      // Direct DOM updates for live header readouts (zero React overhead)
      if (liveSpeedRef.current) {
        liveSpeedRef.current.textContent =
          buf.latestSpeedMbps !== null
            ? `LIVE: ${buf.latestSpeedMbps.toFixed(1)} Mbps`
            : "LIVE: --";
      }
      if (liveLatRef.current) {
        const ll = buf.latestLatency;
        liveLatRef.current.textContent = ll
          ? ll.timedOut || ll.rttMs === null
            ? "LIVE: TIMEOUT"
            : `LIVE: ${ll.rttMs.toFixed(1)} ms`
          : "LIVE: --";
      }

      const settled =
        !isRunningRef.current &&
        anim.speedYMax === targetSpeedY &&
        anim.latYMax === targetLatY &&
        anim.maxTimeMs === targetMaxTime;

      if (!settled) {
        rafIdRef.current = window.requestAnimationFrame(renderFrame);
      } else {
        rafIdRef.current = null;
      }
    };

    const kickLoop = () => {
      if (rafIdRef.current === null) {
        lastTime = performance.now();
        rafIdRef.current = window.requestAnimationFrame(renderFrame);
      }
    };

    kickLoopRef.current = kickLoop;
    kickLoop();

    const observer = new ResizeObserver(() => {
      kickLoop();
    });
    if (speedWrapRef.current) observer.observe(speedWrapRef.current);
    if (latWrapRef.current) observer.observe(latWrapRef.current);

    return () => {
      observer.disconnect();
      if (rafIdRef.current !== null) {
        window.cancelAnimationFrame(rafIdRef.current);
        rafIdRef.current = null;
      }
    };
  }, [telemetryRef]);

  // Wake animation loop whenever test starts or ends
  useEffect(() => {
    kickLoopRef.current();
  }, [isRunning]);

  return (
    <main className="plots-container">
      <div className="plot-pane">
        <div className="plot-header">
          <span>FAST — THROUGHPUT (Mbps)</span>
          <div className="plot-legend">
            <span className="legend-item">
              <span className="legend-swatch dl" />
              DL
            </span>
            <span className="legend-item">
              <span className="legend-swatch ul" />
              UL
            </span>
            <span ref={liveSpeedRef}>LIVE: --</span>
          </div>
        </div>
        <div className="plot-canvas-wrap" ref={speedWrapRef}>
          <canvas className="plot-canvas" ref={speedCanvasRef} />
        </div>
      </div>

      <div className="plot-pane">
        <div className="plot-header">
          <span>STEADY — LATENCY &amp; BUFFERBLOAT (ms)</span>
          <div className="plot-legend">
            <span className="legend-item">
              <span className="legend-swatch lat" />
              RTT
            </span>
            <span className="legend-item">
              <span className="legend-swatch warn" />
              SPIKE / LOSS
            </span>
            <span ref={liveLatRef}>LIVE: --</span>
          </div>
        </div>
        <div className="plot-canvas-wrap" ref={latWrapRef}>
          <canvas className="plot-canvas" ref={latCanvasRef} />
        </div>
      </div>
    </main>
  );
}
