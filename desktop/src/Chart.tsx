import type { Spike } from "./analysis";
import { useId, useState, useMemo } from "react";
import { ChevronDown, Timer } from "lucide-react";
import { colors, jitter, type Point, type Run } from "./data";

export function fmt(v: number | null, precision = 1) {
  return v == null ? "—" : Number(v.toFixed(precision)).toString();
}
export function scoreColor(score: number | null) {
  return score == null
    ? "var(--muted)"
    : score >= 85
      ? "var(--teal)"
      : score >= 60
        ? "var(--gold)"
        : "var(--rose)";
}

function path(
  points: Point[],
  x: (n: number) => number,
  y: (n: number) => number,
) {
  let d = "",
    move = true;
  for (const [t, v] of points) {
    if (v === null) {
      move = true;
      continue;
    }
    d += (move ? "M" : "L") + x(t).toFixed(2) + "," + y(v).toFixed(2);
    move = false;
  }
  return d;
}

export function Spark({ data, color }: { data: Point[]; color: string }) {
  const id = "s" + useId().replace(/[^a-z0-9]/gi, "");
  const pts = data.slice(-42);
  const values = pts.flatMap((p) => (p[1] == null ? [] : [p[1]]));
  if (!values.length) return null;
  const min = Math.min(...values),
    max = Math.max(...values);
  const d = path(
    pts,
    (t) =>
      ((t - pts[0][0]) / Math.max(1, pts[pts.length - 1][0] - pts[0][0])) * 112,
    (v) => (max === min ? 30 : 33 - ((v - min) / (max - min)) * 26),
  );
  return (
    <svg
      className="spark"
      viewBox="0 0 112 43"
      preserveAspectRatio="none"
      aria-hidden
    >
      <defs>
        <linearGradient id={id} x1="0" x2="0" y1="0" y2="1">
          <stop stopColor={color} stopOpacity=".27" />
          <stop offset="1" stopColor={color} stopOpacity="0" />
        </linearGradient>
      </defs>
      {!pts.some((p) => p[1] === null) && (
        <path d={d + "L112,43 L0,43Z"} fill={"url(#" + id + ")"} />
      )}
      <path
        d={d}
        fill="none"
        strokeWidth="1.7"
        stroke={color}
        strokeLinejoin="round"
        vectorEffect="non-scaling-stroke"
      />
    </svg>
  );
}

export function Gauge({ score }: { score: number | null }) {
  const color = scoreColor(score);
  return (
    <svg viewBox="0 0 68 68" className="gauge" aria-hidden>
      {Array.from({ length: 36 }, (_, i) => (
        <path
          key={i}
          d="M34 3V10"
          stroke={i < (score ?? 0) * 0.36 ? color : "var(--line)"}
          strokeWidth="2.9"
          strokeLinecap="round"
          transform={"rotate(" + i * 10 + " 34 34)"}
        />
      ))}
      <path
        stroke={color}
        strokeWidth="3.2"
        strokeLinecap="round"
        strokeLinejoin="round"
        fill="none"
        d="M22 40L29 32L35 37L46 25M37 25H46V34"
      />
    </svg>
  );
}

// Keep each bucket's local extrema and a missing reply when plotting long CLI sessions.
function thin(pts: Point[]) {
  if (pts.length < 900) return pts;
  const stride = Math.ceil(pts.length / 340);
  const result: Point[] = [];
  for (let i = 0; i < pts.length; i += stride) {
    const group = pts.slice(i, i + stride);
    let min = group[0],
      max = min;
    for (const p of group) {
      if (p[1] === null) continue;
      if (min[1] === null || p[1] < min[1]) min = p;
      if (max[1] === null || p[1] > max[1]) max = p;
    }
    const gap = group.find((p) => p[1] === null);
    result.push(
      ...[...new Set(gap ? [min, max, gap] : [min, max])].sort(
        (a, b) => a[0] - b[0],
      ),
    );
  }
  return result;
}

function clock(ms: number) {
  const s = Math.round(ms / 1000);
  return (
    Math.floor(s / 60)
      .toString()
      .padStart(2, "0") +
    ":" +
    String(s % 60).padStart(2, "0")
  );
}
function reading(pts: Point[], time: number) {
  let a = 0,
    b = pts.length;
  while (a < b) {
    const mid = (a + b) >> 1;
    if (pts[mid][0] < time) a = mid + 1;
    else b = mid;
  }
  return a > 0 && (!pts[a] || time - pts[a - 1][0] < pts[a][0] - time)
    ? pts[a - 1]
    : pts[a];
}

export function Chart({
  run,
  focus,
  events,
}: {
  run: Run;
  focus: number;
  events: Spike[];
}) {
  const [mode, setMode] = useState<"Latency" | "Jitter">("Latency");
  const [windowMs, setWindow] = useState(60000);
  const [hover, setHover] = useState<number | null>(null);
  const [hidden, setHidden] = useState<number[]>([]);
  const lines = useMemo(
    () =>
      run.targets.map((t) =>
        mode === "Latency" ? t.points : jitter(t.points),
      ),
    [run.targets, mode],
  );
  const end = Math.max(...lines.map((l) => l[l.length - 1]?.[0] ?? 0), 1000);
  const start = Math.max(0, end - (windowMs || end));
  const data = lines.map((points, i) =>
    hidden.includes(i) ? [] : thin(points.filter((p) => p[0] >= start)),
  );
  const peak = Math.max(
    ...data.flat().map((p) => p[1] ?? 0),
    mode === "Latency" ? 20 : 4,
  );
  const step =
    peak <= 10 ? 1 : peak <= 25 ? 2 : peak <= 100 ? 5 : peak <= 250 ? 10 : 50;
  const top = Math.ceil(peak / (4 * step)) * step * 4;
  const x = (t: number) => ((t - start) / (end - start)) * 1000;
  const y = (n: number) => 200 - (n / top) * 198;
  const time = start + (hover ?? 0) * (end - start);
  const nearest = lines.map((l) => reading(l, time));
  return (
    <section className="panel chart">
      <div className="section-head">
        <h2>Network performance</h2>
        <div className="row tools">
          <div className="segment">
            {(["Latency", "Jitter"] as const).map((m) => (
              <button
                key={m}
                aria-pressed={mode === m}
                onClick={() => setMode(m)}
              >
                {m}
              </button>
            ))}
          </div>
          <label className="select small">
            <Timer />
            <select
              aria-label="Chart time range"
              value={windowMs}
              onChange={(e) => setWindow(+e.target.value)}
            >
              <option value={15000}>Last 15s</option>
              <option value={30000}>Last 30s</option>
              <option value={60000}>Last 60s</option>
              <option value={0}>Full test</option>
            </select>
            <ChevronDown />
          </label>
        </div>
      </div>
      <div className="legend">
        {run.targets.map((t, i) => (
          <button
            key={i}
            title="Toggle series"
            aria-pressed={!hidden.includes(i)}
            onClick={() =>
              setHidden((prev) =>
                prev.includes(i)
                  ? prev.filter((n) => n !== i)
                  : prev.length + 1 === lines.length
                    ? []
                    : [...prev, i],
              )
            }
          >
            <span style={{ background: colors[i] }} />
            {t.name}
          </button>
        ))}
      </div>
      <div
        className="plot"
        role="img"
        aria-label={mode + " over elapsed time, in milliseconds"}
        onPointerLeave={() => setHover(null)}
        onPointerMove={(e) => {
          const r = e.currentTarget.getBoundingClientRect();
          setHover(Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)));
        }}
      >
        {[0, 1, 2, 3, 4].map((n) => (
          <div key={n} className="gridline" style={{ top: n * 25 + "%" }}>
            <span>{((4 - n) * top) / 4} ms</span>
          </div>
        ))}
        {[0, 1, 2, 3, 4, 5, 6].map((n) => (
          <span
            key={n}
            className="tick"
            style={{
              left: (n / 6) * 100 + "%",
              transform:
                "translateX(" + (n === 6 ? -100 : n === 0 ? 0 : -50) + "%)",
            }}
          >
            {clock(start + ((end - start) * n) / 6)}
          </span>
        ))}
        <svg
          viewBox="0 0 1000 200"
          preserveAspectRatio="none"
          className="lines"
        >
          {data.map((pts, i) => {
            if (!pts.length) return null;
            const d = path(pts, x, y);
            return (
              <g key={i}>
                <defs>
                  <linearGradient id={"area" + i} x1="0" x2="0" y1="0" y2="1">
                    <stop
                      stopColor={colors[i]}
                      stopOpacity={focus === i ? 0.19 : 0.075}
                    />
                    <stop offset="1" stopColor={colors[i]} stopOpacity="0" />
                  </linearGradient>
                </defs>
                {!pts.some((p) => p[1] === null) && (
                  <path
                    d={
                      d +
                      "L" +
                      x(pts[pts.length - 1][0]) +
                      ",200L" +
                      x(pts[0][0]) +
                      ",200Z"
                    }
                    fill={"url(#area" + i + ")"}
                  />
                )}
                <path
                  d={d}
                  stroke={colors[i]}
                  strokeWidth={focus === i ? 2.45 : 1.85}
                  vectorEffect="non-scaling-stroke"
                  strokeLinejoin="round"
                  strokeLinecap="round"
                  fill="none"
                  opacity={focus === i ? 1 : 0.91}
                />
                {mode === "Latency" &&
                  pts
                    .filter((p) => p[1] === null)
                    .map((p, n) => (
                      <path
                        key={n}
                        d={"M" + x(p[0]) + " 192v8"}
                        stroke="var(--rose)"
                        strokeWidth={3}
                      />
                    ))}
              </g>
            );
          })}
        </svg>
        {mode === "Latency" &&
          !hidden.includes(focus) &&
          events
            .filter((e) => e.elapsedMs >= start)
            .slice(-100)
            .map((e) => (
              <span
                key={e.probe}
                className="spike-marker"
                style={{
                  left: x(e.elapsedMs) / 10 + "%",
                  top: y(e.rttMs) / 2 + "%",
                }}
                aria-label={
                  "Spike at probe " + e.probe + ", " + fmt(e.rttMs) + " ms"
                }
              />
            ))}
        {!data.some((l) => l.length > 0) && (
          <div className="plotempty">
            {run.targets.some((t) => t.error)
              ? "No measurements available"
              : "Waiting for probes"}
          </div>
        )}
        {data.map((l, i) => {
          const p = hover === null ? l[l.length - 1] : nearest[i];
          return !!l.length && p?.[1] != null && p[0] >= start ? (
            <span
              className="endpoint"
              key={i}
              style={{
                background: colors[i],
                left: x(p[0]) / 10 + "%",
                top: y(p[1]) / 2 + "%",
              }}
            />
          ) : null;
        })}
        {hover !== null && (
          <>
            <div className="cross" style={{ left: hover * 100 + "%" }} />
            <div
              className="tip"
              style={{
                left: hover * 100 + "%",
                transform:
                  hover > 0.55
                    ? "translateX(calc(-100% - 12px))"
                    : "translateX(12px)",
              }}
            >
              <b>
                {clock(time)} · {mode}
              </b>
              {nearest.map(
                (p, i) =>
                  !hidden.includes(i) &&
                  p && (
                    <div key={i}>
                      <span style={{ color: colors[i] }}>
                        {run.targets[i].name}
                      </span>
                      <strong>
                        {Math.abs(time - p[0]) > run.interval * 1.6
                          ? "—"
                          : p[1] == null
                            ? mode === "Latency"
                              ? "Timeout"
                              : "—"
                            : fmt(p[1]) + " ms"}
                      </strong>
                    </div>
                  ),
              )}
            </div>
          </>
        )}
      </div>
    </section>
  );
}

export function ServerIcon({ index, demo }: { index: number; demo: boolean }) {
  if (!demo || index > 2)
    return (
      <span className="letter" style={{ color: colors[index] }}>
        {String.fromCharCode(65 + index)}
      </span>
    );
  return (
    <svg className="flag" viewBox="0 0 30 20" aria-hidden>
      {index === 2 ? (
        <>
          <rect width="30" height="20" fill="#294994" />
          <path d="M0 0L30 20M0 20L30 0" stroke="white" strokeWidth="4" />
          <path d="M0 0L30 20M0 20L30 0" stroke="#dc384c" strokeWidth="1.7" />
          <path d="M15 0V20M0 10H30" stroke="white" strokeWidth="7" />
          <path d="M15 0V20M0 10H30" stroke="#db2d42" strokeWidth="4" />
        </>
      ) : (
        (index === 0
          ? ["#101114", "#ee3c47", "#ffcc46"]
          : ["#e34852", "#f7f7f9", "#2d64c0"]
        ).map((fill, i) => (
          <rect key={i} width="30" y={(i * 20) / 3} height={7} fill={fill} />
        ))
      )}
    </svg>
  );
}
