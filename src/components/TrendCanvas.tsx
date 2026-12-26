import { useCallback, useEffect, useMemo, useRef } from "react";
import { HistoryEntry, ThemeMode } from "../types/telemetry";

interface TrendCanvasProps {
  entries: HistoryEntry[];
  theme: ThemeMode;
}

interface Palette {
  bgRoot: string;
  gridColor: string;
  baselineColor: string;
  textMuted: string;
  dlColor: string;
  ulColor: string;
  warnColor: string;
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
    warnColor: v("--accent-warn"),
  };
}

function pickScaleCeil(maxVal: number, steps: number[]): number {
  for (const s of steps) {
    if (maxVal <= s * 0.9) return s;
  }
  return Math.ceil(maxVal / 500) * 500;
}

function shortTimestamp(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso.slice(0, 16);
  const mm = String(d.getMonth() + 1).padStart(2, "0");
  const dd = String(d.getDate()).padStart(2, "0");
  const hh = String(d.getHours()).padStart(2, "0");
  const mi = String(d.getMinutes()).padStart(2, "0");
  return `${mm}-${dd} ${hh}:${mi}`;
}

export function TrendCanvas({ entries, theme }: TrendCanvasProps) {
  const wrapRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const hoverLabelRef = useRef<HTMLSpanElement>(null);
  const hoverIdxRef = useRef<number | null>(null);

  // Chronological order (oldest -> newest left to right, capped at last 60 runs for readability)
  const series = useMemo(() => [...entries].slice(0, 60).reverse(), [entries]);

  const draw = useCallback(() => {
    const wrap = wrapRef.current;
    const canvas = canvasRef.current;
    if (!wrap || !canvas) return;

    const rect = wrap.getBoundingClientRect();
    const dpr = window.devicePixelRatio || 1;
    const w = Math.max(1, Math.floor(rect.width));
    const h = Math.max(1, Math.floor(rect.height));

    if (
      canvas.width !== Math.floor(w * dpr) ||
      canvas.height !== Math.floor(h * dpr)
    ) {
      canvas.width = Math.max(1, Math.floor(w * dpr));
      canvas.height = Math.max(1, Math.floor(h * dpr));
    }

    const ctx = canvas.getContext("2d", { alpha: false });
    if (!ctx) return;

    const p = readPalette();
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.fillStyle = p.bgRoot;
    ctx.fillRect(0, 0, w, h);

    const padL = 48;
    const padR = 46;
    const padT = 14;
    const padB = 22;
    const plotW = Math.max(1, w - padL - padR);
    const plotH = Math.max(1, h - padT - padB);

    const maxMbps = series.reduce(
      (acc, e) => Math.max(acc, e.downloadMbps, e.uploadMbps),
      0
    );
    const maxBloat = series.reduce(
      (acc, e) => Math.max(acc, e.dlBloatMs, e.ulBloatMs),
      0
    );

    const ySpeedMax = pickScaleCeil(maxMbps, [100, 250, 500, 1000, 1500, 2500]);
    const yBloatMax = pickScaleCeil(maxBloat, [20, 50, 100, 200, 400, 800]);

    ctx.font = '10px "JetBrains Mono", "Consolas", monospace';
    ctx.lineWidth = 1;

    // Horizontal grid + Left (Mbps) and Right (Bloat ms) labels
    const yTicks = 4;
    for (let i = 0; i <= yTicks; i++) {
      const ratio = i / yTicks;
      const y = Math.round(padT + plotH - ratio * plotH) + 0.5;
      ctx.strokeStyle = p.gridColor;
      ctx.beginPath();
      ctx.moveTo(padL, y);
      ctx.lineTo(w - padR, y);
      ctx.stroke();

      ctx.textBaseline = "middle";
      ctx.fillStyle = p.textMuted;
      ctx.textAlign = "right";
      ctx.fillText(Math.round(ySpeedMax * ratio).toString(), padL - 8, y);

      ctx.textAlign = "left";
      ctx.fillStyle = p.warnColor;
      ctx.fillText(`+${Math.round(yBloatMax * ratio)}`, w - padR + 8, y);
    }

    if (series.length === 0) {
      ctx.fillStyle = p.textMuted;
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.fillText("NO TREND DATA YET", padL + plotW * 0.5, padT + plotH * 0.5);
      return;
    }

    const xAt = (idx: number) =>
      series.length === 1
        ? padL + plotW * 0.5
        : padL + (idx / (series.length - 1)) * plotW;

    const ySpeed = (v: number) =>
      padT + plotH - Math.min(1, Math.max(0, v) / ySpeedMax) * plotH;
    const yBloat = (v: number) =>
      padT + plotH - Math.min(1, Math.max(0, v) / yBloatMax) * plotH;

    // X-axis boundary timestamps
    ctx.fillStyle = p.textMuted;
    ctx.textBaseline = "top";
    ctx.textAlign = "left";
    ctx.fillText(shortTimestamp(series[0].timestamp), padL, padT + plotH + 6);
    if (series.length > 1) {
      ctx.textAlign = "right";
      ctx.fillText(
        shortTimestamp(series[series.length - 1].timestamp),
        w - padR,
        padT + plotH + 6
      );
    }

    // Helper to draw crisp telemetry series
    const drawLine = (
      values: number[],
      yMap: (v: number) => number,
      color: string,
      dashed: boolean
    ) => {
      ctx.save();
      ctx.strokeStyle = color;
      ctx.lineWidth = dashed ? 1.25 : 1.75;
      if (dashed) ctx.setLineDash([4, 3]);

      if (values.length > 1) {
        ctx.beginPath();
        values.forEach((val, idx) => {
          const x = xAt(idx);
          const y = yMap(val);
          if (idx === 0) ctx.moveTo(x, y);
          else ctx.lineTo(x, y);
        });
        ctx.stroke();
      }

      ctx.setLineDash([]);
      ctx.fillStyle = color;
      values.forEach((val, idx) => {
        const x = xAt(idx);
        const y = yMap(val);
        const sz = hoverIdxRef.current === idx ? 5 : 3;
        ctx.fillRect(x - sz * 0.5, y - sz * 0.5, sz, sz);
      });
      ctx.restore();
    };

    drawLine(
      series.map((e) => Math.max(e.dlBloatMs, e.ulBloatMs)),
      yBloat,
      p.warnColor,
      true
    );
    drawLine(
      series.map((e) => e.uploadMbps),
      ySpeed,
      p.ulColor,
      false
    );
    drawLine(
      series.map((e) => e.downloadMbps),
      ySpeed,
      p.dlColor,
      false
    );

    // Hover crosshair
    if (
      hoverIdxRef.current !== null &&
      hoverIdxRef.current >= 0 &&
      hoverIdxRef.current < series.length
    ) {
      const cx = Math.round(xAt(hoverIdxRef.current)) + 0.5;
      ctx.save();
      ctx.strokeStyle = p.baselineColor;
      ctx.lineWidth = 1;
      ctx.setLineDash([2, 2]);
      ctx.beginPath();
      ctx.moveTo(cx, padT);
      ctx.lineTo(cx, padT + plotH);
      ctx.stroke();
      ctx.restore();
    }
  }, [series, theme]);

  useEffect(() => {
    hoverIdxRef.current = null;
    if (hoverLabelRef.current) {
      hoverLabelRef.current.textContent = "HOVER POINT TO INSPECT";
    }
    draw();
  }, [draw]);

  useEffect(() => {
    const observer = new ResizeObserver(() => draw());
    if (wrapRef.current) observer.observe(wrapRef.current);
    return () => observer.disconnect();
  }, [draw]);

  const handleMouseMove = (e: React.MouseEvent<HTMLCanvasElement>) => {
    if (series.length === 0 || !canvasRef.current) return;
    const rect = canvasRef.current.getBoundingClientRect();
    const padL = 48;
    const padR = 46;
    const plotW = Math.max(1, rect.width - padL - padR);
    const relX = e.clientX - rect.left - padL;

    const idx =
      series.length === 1
        ? 0
        : Math.max(
            0,
            Math.min(
              series.length - 1,
              Math.round((relX / plotW) * (series.length - 1))
            )
          );

    if (hoverIdxRef.current !== idx) {
      hoverIdxRef.current = idx;
      const item = series[idx];
      if (hoverLabelRef.current && item) {
        const bloat = Math.max(item.dlBloatMs, item.ulBloatMs);
        hoverLabelRef.current.textContent = `${shortTimestamp(item.timestamp)} · DL ${item.downloadMbps.toFixed(1)} · UL ${item.uploadMbps.toFixed(1)} Mbps · BLOAT +${bloat.toFixed(1)} ms (${item.grade})`;
      }
      draw();
    }
  };

  const handleMouseLeave = () => {
    if (hoverIdxRef.current !== null) {
      hoverIdxRef.current = null;
      if (hoverLabelRef.current) {
        hoverLabelRef.current.textContent = "HOVER POINT TO INSPECT";
      }
      draw();
    }
  };

  return (
    <section className="trend-pane" aria-label="Historical performance trend">
      <div className="plot-header">
        <span>TREND — LAST {Math.min(series.length, 60)} RUNS (Mbps / +ms BLOAT)</span>
        <div className="plot-legend">
          <span className="legend-item">
            <span className="legend-swatch dl" />
            DL
          </span>
          <span className="legend-item">
            <span className="legend-swatch ul" />
            UL
          </span>
          <span className="legend-item">
            <span className="legend-swatch warn" />
            MAX BLOAT
          </span>
          <span className="trend-hover-readout" ref={hoverLabelRef}>
            HOVER POINT TO INSPECT
          </span>
        </div>
      </div>
      <div className="plot-canvas-wrap" ref={wrapRef}>
        <canvas
          className="plot-canvas"
          ref={canvasRef}
          onMouseMove={handleMouseMove}
          onMouseLeave={handleMouseLeave}
        />
      </div>
    </section>
  );
}
