import { useState, useEffect, useRef, useMemo } from "react";
import { Channel, invoke } from "@tauri-apps/api/core";
import {
  Route,
  ArrowRight,
  ChevronDown,
  Download,
  Activity,
  Trophy,
  History,
  RefreshCw,
  Check,
  Square,
  ShieldCheck,
} from "lucide-react";
import { type Run, type Series, colors, history, native } from "./data";
import { fmt } from "./Chart";
import {
  type Hop,
  type Snapshot,
  type Baseline,
  type Spike,
  baselines,
  best,
  deltas,
  demoHops,
  difference,
  recommend,
  report,
} from "./analysis";
import "./diagnostics.css";

const ms = (n: number | null) =>
  n == null ? "—" : fmt(n, n < 1 ? 2 : 1) + " ms";
const signed = (n: number | null, suffix: string) =>
  n == null ? "—" : (n > 0 ? "+" : "") + fmt(n, 2) + " " + suffix;
const date = (seconds: number) =>
  new Date(seconds * 1000).toLocaleString(undefined, {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });

function PathChart({ hops }: { hops: Hop[] }) {
  const max = Math.max(1, ...hops.map((h) => best(h)?.ms ?? 0));
  return (
    <div className="path-chart" aria-label="Hop latency">
      <div className="hop headings">
        <span>Hop</span>
        <span>Responder</span>
        <span>Round trip</span>
        <span>Best RTT</span>
        <span>Change</span>
      </div>
      {hops.map((h, i) => {
        const reply = best(h),
          diff = difference(hops, i);
        const mixed =
          h.samples[0] &&
          h.samples[1] &&
          h.samples[0].address !== h.samples[1].address;
        return (
          <div className={"hop " + h.status} key={h.ttl}>
            <span className="hop-node">{h.ttl}</span>
            <div className="responder">
              {reply?.address ?? "No reply"}
              <small>
                {mixed
                  ? "Multiple responders"
                  : h.status === "reached"
                    ? "Destination"
                    : h.status === "unreachable"
                      ? "Unreachable"
                      : h.status === "timeout"
                        ? "Timed out"
                        : h.samples.filter(Boolean).length + "/2 replies"}
              </small>
            </div>
            <span className="latency-meter">
              {reply && (
                <i
                  style={{ width: Math.max(1, (100 * reply.ms) / max) + "%" }}
                />
              )}
            </span>
            <strong>{ms(reply?.ms ?? null)}</strong>
            <span className="hop-change">{signed(diff, "ms")}</span>
            <span className="probe-tip">
              {h.samples.map((s, k) => (
                <span key={k}>
                  Probe {k + 1} ·{" "}
                  {s ? s.address + " · " + ms(s.ms) : "No reply"}
                </span>
              ))}
            </span>
          </div>
        );
      })}
    </div>
  );
}

function Comparison({
  target,
  bases,
  chosen,
  onChange,
  loading,
  err,
  retry,
}: {
  target: Series;
  bases: Baseline[];
  chosen?: Baseline;
  onChange: (id: number) => void;
  loading: boolean;
  err: boolean;
  retry: () => void;
}) {
  return (
    <section className="panel diag-block compare">
      <div className="section-head">
        <h2>
          <History />
          Earlier tests
        </h2>
        {chosen && (
          <label className="select small">
            <History />
            <select
              aria-label="Compare with saved test"
              value={chosen.run.id!}
              onChange={(e) => onChange(+e.target.value)}
            >
              {bases.map((b) => (
                <option value={b.run.id!} key={b.run.id}>
                  #{b.run.id} · {date(b.run.started)}
                </option>
              ))}
            </select>
            <ChevronDown />
          </label>
        )}
      </div>
      {loading ? (
        <p>Reading saved tests…</p>
      ) : err ? (
        <button className="text-action" onClick={retry}>
          Retry comparison
        </button>
      ) : !chosen ? (
        <p>
          No earlier match. Save another test of this server to compare its
          latency, jitter and loss.
        </p>
      ) : (
        <>
          <div className="changes">
            <div>
              <span>Metric</span>
              <span>Earlier</span>
              <span>This test</span>
              <span>Change</span>
            </div>
            {deltas(target, chosen).map((d) => (
              <div key={d.key}>
                <span>{d.label}</span>
                {[d.before, d.after].map((v, i) => (
                  <span key={i}>
                    {v == null ? "—" : d.key === "loss" ? fmt(v) + "%" : ms(v)}
                  </span>
                ))}
                <span
                  style={{
                    color: !d.delta
                      ? "var(--muted)"
                      : d.delta > 0
                        ? "var(--rose)"
                        : "var(--teal)",
                  }}
                >
                  {signed(d.delta, d.unit)}
                </span>
              </div>
            ))}
          </div>
          <p>
            Earlier test · {chosen.target.sent} probes, {chosen.run.interval} ms
            apart. Loss changes use percentage points.
          </p>
        </>
      )}
    </section>
  );
}

function Export({
  run,
  focus,
  path,
  base,
  disabled,
}: {
  run: Run;
  focus: number;
  path?: Snapshot;
  base?: Baseline;
  disabled: boolean;
}) {
  const [details, include] = useState(false);
  const [format, choose] = useState<"txt" | "json">("txt");
  const [result, setResult] = useState("");
  const [error, fail] = useState("");
  const [saving, setSaving] = useState(false);
  async function download() {
    setSaving(true);
    fail("");
    setResult("");
    try {
      const body = report(run, focus, path, base, details, format);
      if (native) {
        const out = await invoke<string>("save_report", { format, body });
        setResult("Saved to " + out);
      } else {
        const url = URL.createObjectURL(
          new Blob([body], {
            type:
              format === "txt"
                ? "text/plain;charset=utf-8"
                : "application/json",
          }),
        );
        const a = document.createElement("a");
        a.href = url;
        a.download = "GameRoute-" + Date.now() + "." + format;
        a.click();
        setTimeout(() => URL.revokeObjectURL(url), 10000);
        setResult("Download requested.");
      }
    } catch (e) {
      fail("Could not export report. " + String(e));
    } finally {
      setSaving(false);
    }
  }
  return (
    <section className="panel diag-block export">
      <div className="export-line">
        <div>
          <h2>
            <ShieldCheck />
            Diagnostic report
          </h2>
          <p>
            All servers, spikes and the selected route and comparison when
            available.
          </p>
        </div>
        <label className="check">
          <input
            type="checkbox"
            checked={details}
            onChange={(e) => include(e.target.checked)}
          />
          Include names and IP addresses
        </label>
        <div className="row">
          <label className="select">
            <Download />
            <select
              aria-label="Report format"
              value={format}
              onChange={(e) =>
                choose(e.target.value === "json" ? "json" : "txt")
              }
            >
              <option value="txt">Text</option>
              <option value="json">JSON + samples</option>
            </select>
            <ChevronDown />
          </label>
          <button
            className="primary"
            disabled={disabled || saving}
            onClick={download}
          >
            <Download />
            {saving ? "Saving…" : "Export report"}
          </button>
        </div>
      </div>
      {result && <p role="status">{result}</p>}
      {error && <p role="alert">{error}</p>}
    </section>
  );
}

type Props = {
  run: Run;
  focus: number;
  setFocus: (n: number) => void;
  events: Spike[];
  busy: (b: boolean) => void;
};
export function Diagnostics({ run, focus, setFocus, events, busy }: Props) {
  const [paths, setPaths] = useState<Record<number, Snapshot>>({});
  const [tracing, setTracing] = useState(false);
  const [error, fail] = useState("");
  const [list, update] = useState<Run[]>([]);
  const [choice, choose] = useState<number | null>(null);
  const [lookup, loading] = useState<"loading" | "failed" | "ready">("loading");
  const [attempt, retry] = useState(0);
  const cancelled = useRef(false);
  const active = useRef(false);
  const target = run.targets[focus];
  const pick = recommend(run);
  const bases = baselines(list, run, focus);
  const base = bases.find((b) => b.run.id === choice) ?? bases[0];
  const simulated = useMemo<Snapshot>(
    () => ({ captured: Date.now(), state: "complete", hops: demoHops(focus) }),
    [focus],
  );
  const path = run.demo ? simulated : paths[focus];
  const hops = path?.hops ?? [];
  const end = hops[hops.length - 1];
  const reached = end?.status === "reached";
  useEffect(() => {
    let valid = true;
    loading("loading");
    history()
      .then((rows) => {
        if (valid) {
          update(rows);
          loading("ready");
        }
      })
      .catch(() => {
        if (valid) loading("failed");
      });
    return () => {
      valid = false;
    };
  }, [attempt]);
  useEffect(
    () => () => {
      if (active.current) {
        cancelled.current = true;
        void invoke("stop_trace").catch(() => {});
        busy(false);
      }
    },
    [busy],
  );
  function select(index: number) {
    if (!tracing) {
      setFocus(index);
      choose(null);
      fail("");
    }
  }
  async function trace() {
    if (active.current || !native || run.demo) return;
    fail("");
    cancelled.current = false;
    active.current = true;
    setTracing(true);
    busy(true);
    const captured = Date.now();
    let probes: Hop[] = [];
    const sync = (state: Snapshot["state"]) => {
      const snapshot = { captured, hops: [...probes], state };
      setPaths((old) => ({ ...old, [focus]: snapshot }));
    };
    sync("running");
    const progress = new Channel<Hop>();
    progress.onmessage = (h) => {
      if (active.current && !cancelled.current) {
        probes.push(h);
        sync("running");
      }
    };
    try {
      probes = await invoke<Hop[]>("trace_route", {
        address: target.address,
        progress,
      });
      sync(cancelled.current ? "stopped" : "complete");
    } catch (e) {
      sync(cancelled.current ? "stopped" : "failed");
      if (!cancelled.current) fail("Trace failed. " + String(e));
    } finally {
      progress.onmessage = () => {};
      active.current = false;
      setTracing(false);
      busy(false);
    }
  }
  async function stop() {
    cancelled.current = true;
    try {
      await invoke("stop_trace");
    } catch (e) {
      cancelled.current = false;
      fail(String(e));
    }
  }
  return (
    <div className="diagnostics">
      <div className="targets" aria-label="Diagnostic server">
        {run.targets.map((t, i) => (
          <button
            key={i}
            aria-pressed={i === focus}
            onClick={() => select(i)}
            disabled={tracing}
          >
            <span className="dot" style={{ background: colors[i] }} />
            {t.name}
            {i === focus && <Check />}
          </button>
        ))}
      </div>
      <div className="diag-grid">
        <section className="panel diag-block path-card">
          <div className="section-head">
            <h2>
              <Route />
              Route to {target.name}
            </h2>
            {run.demo ? (
              <span className="badge">Simulated route</span>
            ) : (
              <button
                className={"primary" + (tracing ? " stop" : "")}
                disabled={!native}
                onClick={tracing ? stop : trace}
              >
                {tracing ? <Square /> : <RefreshCw />}
                {tracing ? "Stop trace" : path ? "Trace again" : "Trace now"}
              </button>
            )}
          </div>
          {!run.demo && (
            <p>
              Trace the current path to {target.address}. Two probes per hop, up
              to 24 hops. This snapshot stays in this view.
            </p>
          )}
          {error && <p role="alert">{error}</p>}
          {path && (
            <div className="path-summary" role="status">
              <span className={reached ? "reached-text" : ""}>
                {tracing
                  ? "Tracing…"
                  : path.state === "stopped"
                    ? "Stopped"
                    : path.state === "failed"
                      ? "Incomplete"
                      : reached
                        ? "Destination reached"
                        : end?.status === "unreachable"
                          ? "Unreachable"
                          : "Hop limit reached"}
              </span>{" "}
              · {hops.length} {hops.length === 1 ? "hop" : "hops"} ·{" "}
              {hops.filter((h) => h.status === "timeout").length} silent
            </div>
          )}
          {hops.length > 0 ? (
            <>
              <PathChart hops={hops} />
              <p>
                Each bar shows the fastest matching reply from your device.
                Change compares adjacent hops. A silent router may still forward
                traffic.
              </p>
            </>
          ) : (
            <div className="route-ready">
              <Route size={44} />
              <h2>
                {tracing ? "Waiting for the first hop" : "Ready to trace"}
              </h2>
              <p>
                {tracing
                  ? "You can stop at any time."
                  : "Start a trace to see responding routers and round-trip times."}
              </p>
            </div>
          )}
        </section>
        <div className="side">
          <section className="panel diag-block pick">
            <h2>
              <Trophy />
              Recommended server
            </h2>
            {pick == null ? (
              <p>
                No clear pick. Compare at least two responding servers in a
                complete test.
              </p>
            ) : (
              <>
                <button
                  className="suggest"
                  disabled={tracing}
                  onClick={() => select(pick)}
                >
                  {run.targets[pick].name}
                  <ArrowRight size={18} />
                </button>
                <p>
                  {run.demo ? "Demo · " : ""}Score{" "}
                  {run.targets[pick].stats.score}/100 ·{" "}
                  {ms(run.targets[pick].stats.p95)} P95 ·{" "}
                  {fmt(run.targets[pick].stats.loss)}% loss
                </p>
                <p>Ranked by quality score, then lower loss, P95 and jitter.</p>
              </>
            )}
          </section>
          <section className="panel diag-block events">
            <div className="section-head">
              <h2>
                <Activity />
                Lag spikes
              </h2>
              <span className="badge neutral">{events.length} detected</span>
            </div>
            <p>
              Compared with the median of replies in the previous 20 probes.
            </p>
            {!!events.length && (
              <div className="spike-list">
                {events.map((e) => (
                  <div key={e.probe}>
                    <span>#{e.probe}</span>
                    <span>{fmt(e.elapsedMs / 1000, 2)} s</span>
                    <strong>{ms(e.rttMs)}</strong>
                    <span>+{ms(e.riseMs)}</span>
                  </div>
                ))}
              </div>
            )}
          </section>
          <Comparison
            target={target}
            bases={bases}
            chosen={base}
            onChange={choose}
            loading={lookup === "loading"}
            err={lookup === "failed"}
            retry={() => retry((n) => n + 1)}
          />
        </div>
      </div>
      <Export
        key={focus}
        run={run}
        path={path}
        focus={focus}
        base={base}
        disabled={tracing || lookup === "loading"}
      />
    </div>
  );
}
