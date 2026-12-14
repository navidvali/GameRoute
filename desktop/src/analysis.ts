import { type Run, type Series, type Point } from "./data";
import { version } from "../package.json";

export type Spike = {
  probe: number;
  elapsedMs: number;
  rttMs: number;
  baselineMs: number;
  riseMs: number;
};
export type Reply = {
  address: string;
  ms: number;
  status: "transit" | "reached" | "unreachable";
};
export type Hop = {
  ttl: number;
  status: Reply["status"] | "timeout";
  samples: [Reply | null, Reply | null];
};
export type Snapshot = {
  hops: Hop[];
  captured: number;
  state: "running" | "complete" | "stopped" | "failed";
};

// Compute the reference from previous probes only, never the candidate itself.
function median(values: number[]) {
  values.sort((a, b) => a - b);
  const mid = values.length >> 1;
  return values.length % 2 ? values[mid] : (values[mid - 1] + values[mid]) / 2;
}

export function spikes(points: Point[]): Spike[] {
  const events: Spike[] = [];
  const previous: number[] = [];
  points.forEach(([elapsedMs, rttMs], i) => {
    if (i > 20 && points[i - 21][1] != null) previous.shift();
    if (rttMs == null) return;
    if (previous.length >= 3) {
      const baselineMs = median([...previous]);
      const mad = median(previous.map((n) => Math.abs(n - baselineMs)));
      const riseMs = rttMs - baselineMs;
      if (riseMs >= Math.max(15, baselineMs * 0.4, 4 * mad))
        events.push({ probe: i + 1, elapsedMs, rttMs, baselineMs, riseMs });
    }
    previous.push(rttMs);
  });
  return events;
}

// Rank only complete, comparable samples. Never choose a winner by array order.
export function recommend(run: Run): number | null {
  if (run.interrupted) return null;
  const valid = run.targets
    .map((t, index) => ({ t, index }))
    .filter(
      ({ t }) =>
        !t.error &&
        t.sent === run.count &&
        t.points.filter((p) => p[1] != null).length >= 3 &&
        t.stats.loss != null &&
        t.stats.loss < 50 &&
        t.stats.p95 != null &&
        t.stats.jitter != null &&
        t.stats.score != null &&
        t.stats.score > 0,
    );
  const order = (a: (typeof valid)[number], b: (typeof valid)[number]) =>
    b.t.stats.score! - a.t.stats.score! ||
    a.t.stats.loss! - b.t.stats.loss! ||
    a.t.stats.p95! - b.t.stats.p95! ||
    a.t.stats.jitter! - b.t.stats.jitter!;
  valid.sort(order);
  return valid.length >= 2 && order(valid[0], valid[1]) !== 0
    ? valid[0].index
    : null;
}

export type Baseline = { run: Run; target: Series };
export function baselines(list: Run[], run: Run, focus: number): Baseline[] {
  const t = run.targets[focus];
  if (t.error || !t.sent) return [];
  return list.flatMap((old) => {
    if (
      old.demo !== run.demo ||
      old.interrupted ||
      old.started > run.started ||
      old.id == null ||
      (run.id != null && old.id >= run.id)
    )
      return [];
    const target = old.targets.find(
      (x) =>
        !x.error &&
        x.sent > 0 &&
        (run.demo ? x.name === t.name : x.address === t.address),
    );
    return target ? [{ run: old, target }] : [];
  });
}

export function best(h: Hop) {
  return h.samples
    .filter((s): s is Reply => s != null && s.status === h.status)
    .sort((a, b) => a.ms - b.ms)[0] as Reply | undefined;
}
export function difference(hops: Hop[], i: number) {
  const here = best(hops[i]),
    previous = i ? best(hops[i - 1]) : null;
  return here && previous ? here.ms - previous.ms : null;
}

// Reserved documentation ranges. The demo never invokes a native trace.
export function demoHops(index: number): Hop[] {
  const times = [
    1.1,
    4.3,
    6.8,
    null,
    11.6,
    15.9 + index * 5,
    19.3 + index * 8,
    23.7 + index * 12,
  ];
  return times.map((ms, i) => {
    const status = i === times.length - 1 ? "reached" : "transit";
    const address = [
      "192.0.2.1",
      "192.0.2.9",
      "192.0.2.42",
      "",
      "198.51.100.7",
      "198.51.100.18",
      "203.0.113.5",
      "203.0.113." + (51 + index),
    ][i];
    return {
      ttl: i + 1,
      status: ms == null ? "timeout" : status,
      samples:
        ms == null
          ? [null, null]
          : [
              { address, ms, status },
              i === 5 ? null : { address, ms: ms + 0.4 + i * 0.1, status },
            ],
    };
  });
}

export const comparisonFields = [
  ["avg", "Average", "ms"],
  ["p95", "P95", "ms"],
  ["jitter", "Jitter", "ms"],
  ["loss", "Loss", "pp"],
] as const;
export function deltas(t: Series, base: Baseline) {
  return comparisonFields.map(([key, label, unit]) => {
    const before = base.target.stats[key],
      after = t.stats[key];
    return {
      key,
      label,
      unit,
      before,
      after,
      delta: before == null || after == null ? null : after - before,
    };
  });
}
export function report(
  run: Run,
  focus: number,
  route: Snapshot | undefined,
  base: Baseline | undefined,
  details: boolean,
  format: "json" | "txt",
) {
  const label = (i: number) =>
    details ? run.targets[i].name : "Server " + (i + 1);
  const winner = recommend(run);
  const path = route && {
    capturedAt: new Date(route.captured).toISOString(),
    state: route.state,
    simulated: run.demo,
    hops: route.hops.map((h, i) => ({
      ttl: h.ttl,
      status: h.status,
      bestMs: best(h)?.ms ?? null,
      deltaMs: difference(route.hops, i),
      samples: h.samples.map(
        (s) =>
          s && {
            address: details ? s.address : undefined,
            ms: s.ms,
            status: s.status,
          },
      ),
    })),
  };
  const servers = run.targets.map((t, i) => ({
    name: label(i),
    address: details ? t.address : undefined,
    sent: t.sent,
    failed: !!t.error,
    metrics: t.stats,
    spikes: spikes(t.points),
    observations: t.points,
  }));
  const comparison = base && {
    startedAt: new Date(base.run.started * 1000).toISOString(),
    sent: base.target.sent,
    intervalMs: base.run.interval,
    changes: deltas(run.targets[focus], base),
  };
  const note =
    "RTTs are in ms. Loss is percent. A missing reply can reflect filtering. Hop RTT differences do not measure individual links.";
  if (format === "json")
    return JSON.stringify(
      {
        app: "GameRoute " + version,
        redacted: !details,
        mode: run.demo ? "demo" : "icmp",
        startedAt: new Date(run.started * 1000).toISOString(),
        interrupted: run.interrupted,
        intervalMs: run.interval,
        requested: run.count,
        selected: label(focus),
        recommended: winner == null ? null : label(winner),
        observationColumns: ["elapsedMs", "rttMsOrNull"],
        servers,
        comparison,
        route: path,
        note,
      },
      null,
      servers.some((t) => t.sent > 10000) ? 0 : 2,
    );
  const num = (n: number | null) =>
    n == null ? "—" : Number(n.toFixed(2)).toString();
  const lines = [
    "GameRoute " +
      version +
      "   /   " +
      (run.demo ? "DEMO DATA" : "ICMP TEST") +
      (run.interrupted ? "   /   STOPPED EARLY" : ""),
    new Date(run.started * 1000).toISOString() +
      "   ·   " +
      run.count +
      " probes requested per server at " +
      run.interval +
      " ms intervals",
    details
      ? "Includes names and addresses"
      : "Server names and addresses omitted",
    "Recommended server   " +
      (winner == null ? "No clear pick" : label(winner)),
    "",
    note,
  ];
  for (const t of servers) {
    const m = t.metrics;
    lines.push(
      "",
      t.name +
        (t.address ? "   " + t.address : "") +
        (t.failed ? "   TEST ERROR" : ""),
      t.sent +
        " sent   ·   Average " +
        num(m.avg) +
        " ms   ·   P95 " +
        num(m.p95) +
        " ms   ·   Jitter " +
        num(m.jitter) +
        " ms   ·   Loss " +
        num(m.loss) +
        "%   ·   Score " +
        num(m.score),
      "Spikes   " + t.spikes.length,
    );
    t.spikes.forEach((s) =>
      lines.push(
        "  #" +
          s.probe +
          " at " +
          num(s.elapsedMs / 1000) +
          " s   " +
          num(s.rttMs) +
          " ms   (+" +
          num(s.riseMs) +
          " ms)",
      ),
    );
  }
  if (comparison) {
    lines.push(
      "",
      "Comparison for " + label(focus) + " with " + comparison.startedAt,
    );
    comparison.changes.forEach((d) =>
      lines.push(
        d.label +
          "   " +
          num(d.before) +
          " → " +
          num(d.after) +
          "   change " +
          num(d.delta) +
          " " +
          d.unit,
      ),
    );
  }
  if (path) {
    lines.push(
      "",
      (path.simulated ? "Simulated route" : "Route snapshot") +
        " for " +
        label(focus) +
        "   " +
        path.capturedAt +
        "   " +
        path.state,
    );
    path.hops.forEach((h) =>
      lines.push(
        "Hop " +
          h.ttl +
          "   " +
          h.status +
          "   " +
          h.samples
            .map((s) =>
              s
                ? (s.address ? s.address + "   " : "") + num(s.ms) + " ms"
                : "*",
            )
            .join("   |   "),
      ),
    );
  }
  return lines.join("\n") + "\n";
}
