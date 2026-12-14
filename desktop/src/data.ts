import { Channel, invoke, isTauri } from "@tauri-apps/api/core";

export const native = isTauri();
export type Point = [number, number | null];
export type Stats = {
  avg: number | null;
  loss: number | null;
  jitter: number | null;
  p50: number | null;
  p95: number | null;
  p99: number | null;
  score: number | null;
};
export type Destination = { name: string; host: string };
export type Profile = { id: string; name: string; targets: Destination[] };
export type Options = {
  count: number;
  interval: number;
  timeout: number;
  save: boolean;
};
export type Series = {
  name: string;
  address: string;
  points: Point[];
  stats: Stats;
  error: string | null;
  sent: number;
};
export type Run = {
  id: number | null;
  started: number;
  demo: boolean;
  interrupted: boolean;
  count: number;
  interval: number;
  targets: Series[];
  warning?: string | null;
};
export type Tick = {
  index: number;
  sample: Point | null;
  address: string;
  error: string | null;
};
export const DEMO: Profile = {
  id: "demo",
  name: "Europe demo",
  targets: ["Frankfurt", "Amsterdam", "London"].map((name) => ({
    name,
    host: "127.0.0.1",
  })),
};
export const defaults: Options = {
  count: 60,
  interval: 500,
  timeout: 1000,
  save: true,
};
export const colors = [
  "var(--gold)",
  "var(--teal)",
  "var(--violet)",
  "var(--rose)",
  "#569df6",
  "#a2b955",
  "#ff844f",
  "#a6adbb",
];

export function read<T>(key: string, fallback: T): T {
  try {
    return (
      JSON.parse(localStorage.getItem("gameroute:" + key) ?? "null") ?? fallback
    );
  } catch {
    return fallback;
  }
}
export function write(key: string, value: unknown) {
  try {
    localStorage.setItem("gameroute:" + key, JSON.stringify(value));
    return true;
  } catch {
    return false;
  }
}
export function jitter(points: Point[]): Point[] {
  return points.map(([t, v], i) => {
    const prev = points[i - 1]?.[1];
    return [t, v == null || prev == null ? null : Math.abs(v - prev)];
  });
}
function values(points: Point[]) {
  return points.flatMap((p) => (p[1] == null ? [] : [p[1]]));
}
function mean(ns: number[]) {
  return ns.length ? ns.reduce((a, b) => a + b, 0) / ns.length : null;
}
// Live display and browser preview mirror the Rust calculation. The native
// command returns the authoritative whole-run results at completion.
export function metrics(points: Point[]): Stats {
  const nums = values(points).sort((a, b) => a - b);
  const percentile = (p: number) =>
    nums[Math.ceil((nums.length * p) / 100) - 1] ?? null;
  const loss = points.length
    ? (100 * (points.length - nums.length)) / points.length
    : null;
  const variation = mean(values(jitter(points)));
  const p95 = percentile(95);
  let score = null;
  if (points.length >= 3) {
    if (!nums.length) score = 0;
    else if (variation != null && p95 != null && loss != null)
      score = Math.round(
        Math.max(
          0,
          100 -
            Math.max(p95 - 30, 0) * 0.5 -
            Math.max(variation - 3, 0) * 1.5 -
            loss * 4,
        ),
      );
  }
  return {
    avg: mean(nums),
    jitter: variation,
    loss,
    score,
    p50: percentile(50),
    p95,
    p99: percentile(99),
  };
}
export function blank(p: Profile, opt: Options): Run {
  return {
    id: null,
    started: Math.floor(Date.now() / 1000),
    demo: p.id === "demo",
    interrupted: false,
    count: opt.count,
    interval: opt.interval,
    targets: p.targets.map((t) => ({
      name: t.name,
      address: t.host,
      points: [],
      sent: 0,
      error: null,
      stats: metrics([]),
    })),
  };
}
function fixtureValue(i: number, k: number): number | null {
  const noise = (seed: number) => {
    const z = Math.sin((k + 31 * i) * 47.28 + seed) * 4179.084;
    return z - Math.floor(z);
  };
  const spike = (n: number, h: number) =>
    h * Math.max(0, 1 - Math.abs(k - n) / 1.45);
  const a = Math.sin(k / 5 + i * 4) * 2.25 + Math.sin(k / 1.94) * 1.68;
  if (i === 2 && k === 80) return null;
  const v =
    [23.5, 36, 48][i] +
    a +
    ((noise(7) - 0.5) * 7 + (noise(2) - 0.5) * 3) * (i * 0.22 + 1) +
    [
      spike(21, 8) + spike(54, 19) + spike(91, 7),
      spike(35, 14) + spike(69, 8) + spike(98, 17),
      spike(13, 12) + spike(44, 20) + spike(72, 12) + spike(106, 23),
    ][i];
  return Math.round(v * 10) / 10;
}
export function example(): Run {
  const run = blank(DEMO, { ...defaults, count: 120 });
  for (const [i, t] of run.targets.entries()) {
    t.points = Array.from({ length: 120 }, (_, k) => [
      (k + 1) * 500,
      fixtureValue(i, k),
    ]);
    t.sent = t.points.length;
    t.stats = metrics(t.points);
  }
  return run;
}

export function applyTick(run: Run, tick: Tick): Run {
  return {
    ...run,
    targets: run.targets.map((t, i) => {
      if (tick.index !== i) return t;
      const points = tick.sample ? [...t.points, tick.sample] : t.points;
      return {
        ...t,
        address: tick.address,
        error: tick.error,
        points,
        sent: points.length,
        stats: metrics(points.slice(-20)),
      };
    }),
  };
}

export async function test(
  profile: Profile,
  opt: Options,
  send: (tick: Tick) => void,
  signal: AbortSignal,
): Promise<Run> {
  if (native) {
    const progress = new Channel<Tick>();
    progress.onmessage = send;
    return invoke<Run>("start_test", {
      request: {
        ...opt,
        targets: profile.targets,
        demo: profile.id === "demo",
      },
      progress,
    });
  }
  if (profile.id !== "demo")
    throw Error("Real ICMP tests require the GameRoute desktop application.");
  let run = blank(profile, opt);
  for (let k = 0; k < opt.count && !signal.aborted; k++) {
    if (k)
      await new Promise<void>((done) => {
        const stop = () => {
          clearTimeout(timer);
          done();
        };
        const timer = setTimeout(() => {
          signal.removeEventListener("abort", stop);
          done();
        }, opt.interval);
        signal.addEventListener("abort", stop, { once: true });
      });
    if (signal.aborted) break;
    for (const [i, t] of run.targets.entries()) {
      const value = fixtureValue(i, k % 120);
      const sample: Point = [k * opt.interval + (value ?? 200), value];
      const tick = { index: i, sample, address: t.address, error: null };
      run = applyTick(run, tick);
      send(tick);
    }
  }
  run.interrupted = signal.aborted;
  for (const t of run.targets) t.stats = metrics(t.points);
  if (opt.save) {
    let old: Run[];
    try {
      old = browserHistory();
    } catch (e) {
      run.warning = String(e);
      return run;
    }
    run.id = (old[0]?.id ?? 0) + 1;
    if (!write("history", [run, ...old].slice(0, 30))) {
      run.id = null;
      run.warning = "Browser storage unavailable. Results are temporary.";
    }
  }
  return run;
}
export function stopTest() {
  return native ? invoke<void>("stop_test") : Promise.resolve();
}
export async function history(id?: number): Promise<Run[]> {
  if (native) return invoke<Run[]>("history", { id: id ?? null });
  return browserHistory().filter((r) => id == null || id === r.id);
}

// Validate stored preferences before using them to schedule a test.
export function initialOptions(): Options {
  const value = read<Partial<Options>>("options", {});
  const valid = (n: unknown, min: number, max: number, fallback: number) =>
    typeof n === "number" && Number.isInteger(n) && n >= min && n <= max
      ? n
      : fallback;
  return {
    count: valid(value.count, 3, 600, defaults.count),
    interval: valid(value.interval, 250, 5000, defaults.interval),
    timeout: valid(value.timeout, 200, 5000, defaults.timeout),
    save: typeof value.save === "boolean" ? value.save : defaults.save,
  };
}

export function hostError(host: string) {
  if (/^[0-9.]+$/.test(host)) {
    const parts = host.split(".");
    if (
      parts.length !== 4 ||
      parts.some((n) => !/^(0|[1-9][0-9]{0,2})$/.test(n) || Number(n) > 255)
    )
      return "Use four decimal IPv4 octets from 0 to 255.";
    if (
      host === "0.0.0.0" ||
      host === "255.255.255.255" ||
      (Number(parts[0]) >= 224 && Number(parts[0]) <= 239)
    )
      return "Choose a single unicast IPv4 address.";
  } else if (
    host
      .replace(/\.$/, "")
      .split(".")
      .some((label) => !/^[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?$/i.test(label))
  ) {
    return "Use an ASCII hostname or IPv4 address without a URL or port.";
  }
  return "";
}

export function initialProfiles(): Profile[] {
  const list = read<Profile[]>("profiles", []);
  if (!Array.isArray(list)) return [];
  return list.filter(
    (p) =>
      p &&
      typeof p.name === "string" &&
      typeof p.id === "string" &&
      p.id !== "demo" &&
      Array.isArray(p.targets) &&
      p.targets.length > 0 &&
      p.targets.length <= 8 &&
      p.targets.every(
        (t: Destination) =>
          t && typeof t.name === "string" && typeof t.host === "string",
      ),
  );
}

function browserHistory(): Run[] {
  const list = read<Run[]>("history", []);
  if (
    !Array.isArray(list) ||
    !list.every(
      (r) =>
        r &&
        Number.isInteger(r.id) &&
        Array.isArray(r.targets) &&
        r.targets.length > 0 &&
        r.targets.length <= 8 &&
        r.targets.every(
          (t: Series) =>
            t &&
            typeof t.name === "string" &&
            t.stats &&
            Array.isArray(t.points) &&
            t.points.every(
              (p: Point) =>
                Array.isArray(p) &&
                Number.isFinite(p[0]) &&
                (p[1] == null || Number.isFinite(p[1])),
            ),
        ),
    )
  ) {
    throw Error(
      "Browser history is unreadable. Existing entries were left untouched.",
    );
  }
  return list;
}
