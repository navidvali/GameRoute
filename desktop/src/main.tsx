import { version } from "../package.json";
import {
  useState,
  useMemo,
  useEffect,
  useRef,
  type ReactNode,
  type FormEvent,
} from "react";
import { createRoot } from "react-dom/client";
import {
  Route,
  Activity,
  History as HistoryIcon,
  Gamepad2,
  Sun,
  Moon,
  Settings2,
  Play,
  Square,
  ChevronDown,
  ChevronRight,
  Check,
  Plus,
  Trash2,
  Pencil,
  X,
  ArrowLeft,
  ShieldCheck,
  Radio,
  Timer,
  ChartNoAxesColumn,
  WifiOff,
  Gauge as GaugeIcon,
  Info,
  Server,
  Monitor,
  ArrowUpRight,
  AlertCircle,
} from "lucide-react";
import { Chart, Spark, Gauge, ServerIcon, fmt, scoreColor } from "./Chart";
import {
  type Profile,
  type Series,
  type Run,
  type Options,
  DEMO,
  defaults,
  initialProfiles,
  initialOptions,
  hostError,
  example,
  colors,
  test,
  history,
  stopTest,
  applyTick,
  blank,
  native,
  read,
  write,
  jitter,
} from "./data";
import "./style.css";
import { Diagnostics } from "./Diagnostics";
import { spikes } from "./analysis";

const pages = ["Monitor", "History", "Game profiles"] as const;
type Page = (typeof pages)[number];
const icons = [Activity, HistoryIcon, Gamepad2];
const emptyProfile = (): Profile => ({
  id: "",
  name: "",
  targets: [{ name: "", host: "" }],
});
const when = (run: Run) =>
  new Date(run.started * 1000).toLocaleString(undefined, {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  });

function Metrics({
  target: t,
  explain,
}: {
  target: Series;
  explain: () => void;
}) {
  const { avg, jitter: variation, loss, score } = t.stats;
  const cards = [
    {
      title: "Avg latency",
      value: avg,
      unit: "ms",
      icon: Timer,
      color: "var(--gold)",
      data: t.points,
    },
    {
      title: "Jitter",
      value: variation,
      unit: "ms",
      icon: Activity,
      color: "var(--teal)",
      data: jitter(t.points),
    },
    {
      title: "Packet loss",
      value: loss,
      unit: "%",
      icon: WifiOff,
      color: "var(--violet)",
      data: t.points.map(
        ([x, v]) => [x, v === null ? 1 : 0] as [number, number],
      ),
    },
    {
      title: "Quality score",
      value: score,
      unit: "/ 100",
      icon: GaugeIcon,
      color: scoreColor(score),
      data: [],
    },
  ];
  return (
    <div className="metrics">
      {cards.map(({ title, value, unit, icon: Icon, color, data }, i) => (
        <div
          className={"panel metric" + (fmt(value).length > 4 ? " wide" : "")}
          key={title}
        >
          <div className="metricname">
            <Icon style={{ color }} size={17} />
            {title}
            {i === 3 && (
              <button
                className="info"
                onClick={explain}
                aria-label="About the quality score"
              >
                <Info size={14} />
              </button>
            )}
          </div>
          <div className="measurement">
            <strong>{fmt(value)}</strong>
            <span>{unit}</span>
          </div>
          {i === 3 ? (
            <Gauge score={score} />
          ) : (
            <Spark data={data} color={color} />
          )}
        </div>
      ))}
    </div>
  );
}

function Table({
  run,
  focus,
  setFocus,
}: {
  run: Run;
  focus: number;
  setFocus: (i: number) => void;
}) {
  return (
    <section className="panel table-panel">
      <div className="section-head">
        <h2>Server comparison</h2>
        <span className="subtle">
          {run.targets.length} server{run.targets.length !== 1 ? "s" : ""}
        </span>
      </div>
      <div className="scroller">
        <table>
          <thead>
            <tr>
              {[
                "Server",
                "Avg latency",
                "P95",
                "P99",
                "Jitter",
                "Loss",
                "Score",
                "",
              ].map((s) => (
                <th key={s}>{s}</th>
              ))}
            </tr>
          </thead>
          <tbody>
            {run.targets.map((t, i) => (
              <tr
                key={i}
                className={i === focus ? "chosen" : ""}
                onClick={() => setFocus(i)}
              >
                <td>
                  <button
                    aria-pressed={i === focus}
                    onClick={() => setFocus(i)}
                  >
                    <span className="dot" style={{ background: colors[i] }} />
                    <ServerIcon
                      index={i}
                      demo={run.demo && t.name === DEMO.targets[i]?.name}
                    />
                    <span className="server-name">
                      {t.name}
                      {!run.demo && t.address !== t.name && (
                        <small>{t.address}</small>
                      )}
                    </span>
                  </button>
                </td>
                {[
                  t.stats.avg,
                  t.stats.p95,
                  t.stats.p99,
                  t.stats.jitter,
                  t.stats.loss,
                ].map((v, k) => (
                  <td key={k}>
                    {fmt(v)}
                    {v != null && (
                      <span className="unit">{k === 4 ? "%" : " ms"}</span>
                    )}
                  </td>
                ))}
                <td>
                  <div
                    className="score"
                    style={{ color: scoreColor(t.stats.score) }}
                  >
                    <span className="bar">
                      <i style={{ width: (t.stats.score ?? 0) + "%" }} />
                    </span>
                    {fmt(t.stats.score, 0)}
                  </div>
                </td>
                <td>
                  {focus === i ? (
                    <Check size={16} color="var(--gold)" />
                  ) : (
                    <ChevronRight size={16} />
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </section>
  );
}

function Results({
  run,
  focus,
  setFocus,
  explain,
  live = false,
  tracing,
  setTracing,
}: {
  run: Run;
  focus: number;
  setFocus: (n: number) => void;
  explain: () => void;
  live?: boolean;
  tracing: boolean;
  setTracing: (v: boolean) => void;
}) {
  const t = run.targets[focus] ?? run.targets[0];
  const [view, show] = useState<"initial" | "charts" | "diagnostics">(
    "initial",
  );
  const events = useMemo(() => spikes(t?.points ?? []), [t?.points]);
  const diagnostic = view === "diagnostics";
  if (!t) return null;
  return (
    <>
      <div className="context">
        <span className="dot" style={{ background: colors[focus] }} />
        <strong>{t.name}</strong>
        <span>·</span>
        {live ? "Last " + Math.min(t.sent, 20) + " probes" : t.sent + " probes"}
        <span>·</span>
        {run.interval} ms interval{run.interrupted && " · Stopped early"}
        <span className="diag-link">
          {!!events.length && (
            <span className="spike-count">
              {events.length} {events.length === 1 ? "spike" : "spikes"}
            </span>
          )}
          {!live && (
            <button
              className="text-action"
              disabled={tracing}
              onClick={() => show(diagnostic ? "charts" : "diagnostics")}
            >
              {diagnostic ? <Activity /> : <Route />}
              {diagnostic ? "Back to charts" : "Diagnostics"}
            </button>
          )}
        </span>
      </div>
      {run.targets.map(
        (t, i) =>
          t.error && (
            <div key={i} className="notice warn">
              <AlertCircle size={17} />
              {t.name} — {t.error}
            </div>
          ),
      )}
      {view !== "initial" && (
        <div hidden={!diagnostic}>
          <Diagnostics
            run={run}
            focus={focus}
            setFocus={setFocus}
            events={events}
            busy={setTracing}
          />
        </div>
      )}
      <div hidden={diagnostic}>
        <Metrics target={t} explain={explain} />
        <Chart run={run} focus={focus} events={events} />
        <Table run={run} focus={focus} setFocus={setFocus} />
      </div>
    </>
  );
}

function Modal({
  title,
  close,
  children,
}: {
  title: string;
  close: () => void;
  children: ReactNode;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    ref.current?.showModal();
  }, []);
  return (
    <dialog
      ref={ref}
      onCancel={close}
      onClick={(e) => {
        if (e.target === ref.current) close();
      }}
      aria-label={title}
    >
      <div className="modal-content">
        <div className="section-head">
          <h2>{title}</h2>
          <button className="icon" aria-label="Close dialog" onClick={close}>
            <X />
          </button>
        </div>
        {children}
      </div>
    </dialog>
  );
}

function ProfileEditor({
  item,
  save,
  close,
}: {
  item: Profile;
  save: (profile: Profile) => void;
  close: () => void;
}) {
  const [profile, set] = useState(item);
  const [error, fail] = useState("");
  function submit(e: FormEvent) {
    e.preventDefault();
    const targets = profile.targets.map((t) => ({
      name: t.name.trim(),
      host: t.host.trim(),
    }));
    if (
      !profile.name.trim() ||
      targets.some((t) => !t.name || !t.host || /[\s:/\\]/.test(t.host))
    )
      return fail(
        "Enter a name and a hostname or IPv4 address for each server. Omit ports and URLs.",
      );
    for (const t of targets) {
      const problem = hostError(t.host);
      if (problem) return fail(t.name + " — " + problem);
    }
    if (
      new Set(targets.map((t) => t.host.toLowerCase())).size !== targets.length
    )
      return fail("Use a different address for each server.");
    save({
      ...profile,
      id: item.id || Date.now().toString(),
      name: profile.name.trim(),
      targets,
    });
  }
  return (
    <Modal
      title={item.id ? "Edit game profile" : "New game profile"}
      close={close}
    >
      <form onSubmit={submit}>
        <label>
          Profile name
          <input
            required
            maxLength={42}
            placeholder="My game · Europe"
            value={profile.name}
            onChange={(e) => set({ ...profile, name: e.target.value })}
          />
        </label>
        <p>
          Use an IPv4 address or a published ping host for each game region.
          Some game servers block ICMP.
        </p>
        {profile.targets.map((t, i) => (
          <div className="edit-row" key={i}>
            {(["name", "host"] as const).map((k) => (
              <label key={k}>
                {k === "name" ? "Server name" : "Hostname or IPv4"}
                <input
                  required
                  maxLength={k === "name" ? 48 : 253}
                  placeholder={k === "name" ? "Frankfurt" : "ping.example.org"}
                  value={t[k]}
                  onChange={(e) =>
                    set({
                      ...profile,
                      targets: profile.targets.map((v, n) =>
                        n === i ? { ...v, [k]: e.target.value } : v,
                      ),
                    })
                  }
                />
              </label>
            ))}
            <button
              type="button"
              className="icon"
              disabled={profile.targets.length === 1}
              onClick={() =>
                set({
                  ...profile,
                  targets: profile.targets.filter((_, n) => n !== i),
                })
              }
              aria-label={"Remove server " + (i + 1)}
            >
              <Trash2 size={16} />
            </button>
          </div>
        ))}
        <button
          className="text-action"
          type="button"
          disabled={profile.targets.length >= 8}
          onClick={() =>
            set({
              ...profile,
              targets: [...profile.targets, { name: "", host: "" }],
            })
          }
        >
          <Plus /> Add server
        </button>
        {error && (
          <p role="alert" className="warn">
            {error}
          </p>
        )}
        <div className="actions">
          <button type="button" className="secondary" onClick={close}>
            Cancel
          </button>
          <button className="primary">Save profile</button>
        </div>
      </form>
    </Modal>
  );
}
function Preferences({
  initial,
  save,
  close,
}: {
  initial: Options;
  save: (o: Options) => void;
  close: () => void;
}) {
  const [opts, set] = useState(initial);
  return (
    <Modal title="Test settings" close={close}>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          save(opts);
        }}
      >
        <label>
          Probes per server
          <input
            type="number"
            min="3"
            max="600"
            required
            value={opts.count || ""}
            onChange={(e) => set({ ...opts, count: +e.target.value })}
          />
        </label>
        <div className="pair">
          <label>
            Interval (ms)
            <input
              type="number"
              min="250"
              max="5000"
              required
              value={opts.interval || ""}
              onChange={(e) => set({ ...opts, interval: +e.target.value })}
            />
          </label>
          <label>
            ICMP timeout (ms)
            <input
              type="number"
              min="200"
              max="5000"
              required
              value={opts.timeout || ""}
              onChange={(e) => set({ ...opts, timeout: +e.target.value })}
            />
          </label>
        </div>
        <label className="check">
          <input
            type="checkbox"
            checked={opts.save}
            onChange={(e) => set({ ...opts, save: e.target.checked })}
          />
          Save test history on this device
        </label>
        <p>
          {native
            ? "Desktop and CLI tests share an unencrypted SQLite file."
            : "The browser preview stores up to 30 demo tests locally."}{" "}
          Changes apply to the next test.
        </p>
        <div className="actions">
          <button
            type="button"
            className="secondary"
            onClick={() => set(defaults)}
          >
            Restore defaults
          </button>
          <button className="primary">Save settings</button>
        </div>
      </form>
    </Modal>
  );
}

function App() {
  const [page, go] = useState<Page>("Monitor");
  const [light, toggle] = useState(() => read("light", false));
  const [custom, setCustom] = useState<Profile[]>(initialProfiles);
  const [opts, setOpts] = useState(initialOptions);
  const [profile, setProfile] = useState<Profile>(DEMO);
  const [edit, setEdit] = useState<Profile | null>(null);
  const [remove, setRemove] = useState<Profile | null>(null);
  const [modal, setModal] = useState<"settings" | "score" | null>(null);
  const [run, setRun] = useState<Run>(example);
  const [focus, setFocus] = useState(0);
  const [recordFocus, setRecordFocus] = useState(0);
  const [tracing, setTracing] = useState(false);
  const [active, setActive] = useState(false);
  const [stopping, setStopping] = useState(false);
  const [sample, setSample] = useState(true);
  const [recent, setRecent] = useState<Run[]>([]);
  const [record, setRecord] = useState<Run | null>(null);
  const [historyError, setHistoryError] = useState(false);
  const [retry, setRetry] = useState(0);
  const [message, notify] = useState("");
  const [loading, busy] = useState(false);
  const abort = useRef<AbortController | null>(null);
  const profiles = [DEMO, ...custom];
  useEffect(() => {
    document.documentElement.dataset.theme = light ? "light" : "dark";
  }, [light]);
  useEffect(() => {
    if (page !== "History") return;
    let current = true;
    busy(true);
    setHistoryError(false);
    history()
      .then((rows) => {
        if (current) setRecent(rows);
      })
      .catch((e) => {
        if (current) {
          setHistoryError(true);
          notify(String(e));
        }
      })
      .finally(() => {
        if (current) busy(false);
      });
    return () => {
      current = false;
    };
  }, [page, active, retry]);
  function change(p: Page) {
    go(p);
    notify("");
    setRecord(null);
  }
  function select(p: Profile) {
    if (active) return;
    setProfile(p);
    setRun(p.id === "demo" ? example() : blank(p, opts));
    setFocus(0);
    setSample(true);
    change("Monitor");
  }
  async function start() {
    if (active) return;
    const ctrl = new AbortController();
    abort.current = ctrl;
    setFocus(0);
    notify("");
    setRun(blank(profile, opts));
    setSample(false);
    setActive(true);
    try {
      const result = await test(
        profile,
        opts,
        (t) => {
          if (abort.current === ctrl) setRun((prev) => applyTick(prev, t));
        },
        ctrl.signal,
      );
      setRun(result);
      if (result.warning) notify(result.warning);
      else if (
        !result.interrupted &&
        result.targets.every((t) => t.sent > 0 && t.stats.loss === 100)
      )
        notify(
          "No replies from any server. Check whether they accept ICMP and try a longer timeout.",
        );
    } catch (e) {
      setSample(true);
      setRun(profile.id === "demo" ? example() : blank(profile, opts));
      notify("Test could not finish. " + String(e));
    } finally {
      abort.current = null;
      setActive(false);
      setStopping(false);
    }
  }
  async function stop() {
    setStopping(true);
    abort.current?.abort();
    try {
      await stopTest();
    } catch (e) {
      notify(String(e));
      setStopping(false);
    }
  }
  async function inspect(id: number) {
    busy(true);
    try {
      const [full] = await history(id);
      if (!full) throw Error("The selected test is no longer available.");
      setRecord(full);
      setRecordFocus(0);
    } catch (e) {
      notify(String(e));
    } finally {
      busy(false);
    }
  }
  function persist(key: string, value: unknown) {
    if (!write(key, value))
      notify(
        "Storage is unavailable. Changes will last only until you close this window.",
      );
  }
  function saveProfile(p: Profile) {
    const updated = custom.some((t) => t.id === p.id)
      ? custom.map((t) => (t.id === p.id ? p : t))
      : [...custom, p];
    setCustom(updated);
    setEdit(null);
    select(p);
    persist("profiles", updated);
  }
  const progress = Math.max(0, ...run.targets.map((t) => t.sent));
  return (
    <>
      <header>
        <div className="wrap top">
          <button
            className="brand"
            onClick={() => change("Monitor")}
            aria-label="GameRoute home"
          >
            <svg width="36" height="32" viewBox="0 0 64 48">
              <path
                fill="currentColor"
                d="M18 2H54L48 12H24L15 27L20 35H31L36 27H25L30 18H53L37 45H14L4 27ZM45 38L51 28L60 45H49Z"
              />
            </svg>
            GameRoute
          </button>
          <nav>
            {pages.map((p, i) => {
              const Icon = icons[i];
              return (
                <button
                  key={p}
                  aria-current={page === p ? "page" : undefined}
                  onClick={() => change(p)}
                >
                  <Icon />
                  {p}
                  {p === "Monitor" && active && <span className="pulse" />}
                </button>
              );
            })}
          </nav>
          <div className="right">
            <span className="local">
              {native ? <ShieldCheck /> : <Monitor />}
              {native ? "Local mode" : "Browser preview"}
            </span>
            <button
              className="icon"
              title={light ? "Dark theme" : "Light theme"}
              aria-label="Switch theme"
              onClick={() => {
                toggle(!light);
                persist("light", !light);
              }}
            >
              {light ? <Moon /> : <Sun />}
            </button>
            <button
              className="icon"
              title="Test settings"
              aria-label="Test settings"
              onClick={() => setModal("settings")}
            >
              <Settings2 />
            </button>
          </div>
        </div>
      </header>
      <main className="wrap">
        {message && (
          <div role="alert" className="notice warn">
            <AlertCircle />
            {message}
            <button
              className="icon"
              aria-label="Dismiss message"
              onClick={() => notify("")}
            >
              <X />
            </button>
          </div>
        )}
        {page === "Monitor" && (
          <>
            <div className="page-head">
              <div className="row">
                <h1>Connection monitor</h1>
                {active ? (
                  <span className="badge live">
                    <span className="pulse" />
                    {run.demo ? "Demo" : "Live"} · {progress}/{run.count}
                  </span>
                ) : run.demo ? (
                  <span className="badge">
                    <span className="dot" />
                    {sample ? "Demo data" : native ? "UDP demo" : "Simulation"}
                  </span>
                ) : (
                  <span className="badge neutral">
                    {sample
                      ? "Ready"
                      : run.interrupted
                        ? "Stopped"
                        : run.targets.some((t) => t.error)
                          ? "Check server errors"
                          : "Finished"}
                  </span>
                )}
              </div>
              <div className="row controls">
                <label className="select">
                  <Gamepad2 />
                  <select
                    aria-label="Game profile"
                    disabled={active}
                    value={profile.id}
                    onChange={(e) => {
                      const selected = profiles.find(
                        (p) => p.id === e.target.value,
                      );
                      if (selected) select(selected);
                      else setEdit(emptyProfile());
                    }}
                  >
                    {profiles.map((p) => (
                      <option value={p.id} key={p.id}>
                        {p.name}
                      </option>
                    ))}
                    <option value="new">+ New profile</option>
                  </select>
                  <ChevronDown />
                </label>
                <button
                  className={"primary" + (active ? " stop" : "")}
                  disabled={tracing || stopping || (!native && !run.demo)}
                  onClick={active ? stop : start}
                >
                  {active ? (
                    <Square fill="currentColor" />
                  ) : (
                    <Play fill="currentColor" />
                  )}
                  {stopping ? "Stopping…" : active ? "Stop test" : "Start test"}
                </button>
              </div>
            </div>
            {!native && !run.demo && (
              <div className="notice">
                <Info />
                Real ICMP probes require the desktop app. Choose Europe demo to
                simulate a test.
              </div>
            )}
            {sample && !run.demo ? (
              <div className="panel empty">
                <Radio />
                <h2>{profile.name}</h2>
                <p>{profile.targets.map((t) => t.name).join(" · ")}</p>
                <p>
                  {opts.count} probes per server, {opts.interval} ms apart
                </p>
              </div>
            ) : (
              <Results
                key={profile.id + (active ? "-running" : "")}
                tracing={tracing}
                setTracing={setTracing}
                run={run}
                focus={focus}
                setFocus={setFocus}
                explain={() => setModal("score")}
                live={active}
              />
            )}
            <div className="footer">
              <span>
                {sample && run.demo
                  ? "Illustrative demo data"
                  : active
                    ? "Running test"
                    : run.id
                      ? "Saved test #" + run.id
                      : profile.name}
              </span>
              <span>GameRoute v{version}</span>
            </div>
          </>
        )}
        {page === "Game profiles" && (
          <>
            <div className="page-head">
              <h1>Game profiles</h1>
              <button
                className="primary"
                disabled={active}
                onClick={() => setEdit(emptyProfile())}
              >
                <Plus />
                New profile
              </button>
            </div>
            <p className="intro">
              Group up to eight test destinations per game. Choose a profile to
              compare its servers.
            </p>
            <div className="profiles">
              {profiles.map((p) => (
                <article className="panel profile" key={p.id}>
                  <div className="section-head">
                    <span className="chipicon">
                      <Gamepad2 />
                    </span>
                    <h2>{p.name}</h2>
                    {p.id === "demo" ? (
                      <span className="badge">Demo</span>
                    ) : (
                      <div className="row">
                        <button
                          disabled={active}
                          aria-label={"Edit " + p.name}
                          className="icon"
                          onClick={() => setEdit(p)}
                        >
                          <Pencil />
                        </button>
                        <button
                          disabled={active}
                          aria-label={"Delete " + p.name}
                          className="icon"
                          onClick={() => setRemove(p)}
                        >
                          <Trash2 />
                        </button>
                      </div>
                    )}
                  </div>
                  <div className="destinations">
                    {p.targets.map((t, i) => (
                      <div key={i}>
                        <span
                          className="dot"
                          style={{ background: colors[i] }}
                        />
                        {t.name}
                        <small>{p.id === "demo" ? "Simulated" : t.host}</small>
                      </div>
                    ))}
                  </div>
                  <button
                    className="secondary"
                    disabled={active}
                    onClick={() => select(p)}
                  >
                    Open in monitor <ArrowUpRight />
                  </button>
                </article>
              ))}
            </div>
          </>
        )}
        {page === "History" &&
          (record ? (
            <>
              <button className="text-action" onClick={() => setRecord(null)}>
                <ArrowLeft />
                All tests
              </button>
              <div className="page-head history-head">
                <h1>Test #{record.id}</h1>
                {record.demo && <span className="badge">Demo</span>}
                <small>{when(record)}</small>
              </div>
              <Results
                tracing={tracing}
                setTracing={setTracing}
                run={record}
                focus={recordFocus}
                setFocus={setRecordFocus}
                explain={() => setModal("score")}
              />
            </>
          ) : (
            <>
              <div className="page-head">
                <h1>Test history</h1>
                <span className="subtle">
                  {native ? "Recent SQLite sessions" : "Saved in this browser"}
                </span>
              </div>
              <p className="intro">
                Open a test to inspect the latency and jitter of each server
                over time.
              </p>
              {historyError ? (
                <div className="panel empty">
                  <AlertCircle />
                  <h2>History unavailable</h2>
                  <button
                    className="secondary"
                    onClick={() => {
                      notify("");
                      setRetry((n) => n + 1);
                    }}
                  >
                    Retry history
                  </button>
                </div>
              ) : !recent.length ? (
                <div className="panel empty">
                  <HistoryIcon />
                  <h2>{loading ? "Loading history…" : "No saved tests yet"}</h2>
                  <p>
                    {opts.save
                      ? "Completed tests will appear here."
                      : "Enable history in Test settings to save new tests."}
                  </p>
                  <button
                    className="secondary"
                    onClick={() => change("Monitor")}
                  >
                    Open monitor
                  </button>
                </div>
              ) : (
                <section className="panel history-list">
                  {recent.map((r) => (
                    <button
                      key={r.id}
                      onClick={() => inspect(r.id!)}
                      disabled={loading}
                    >
                      <span className="chipicon">
                        <ChartNoAxesColumn />
                      </span>
                      <span>
                        <b>
                          Test #{r.id} {r.demo ? " · Demo" : ""}
                          {r.interrupted ? " · Stopped" : ""}
                        </b>
                        <small>{when(r)}</small>
                      </span>
                      <span className="names">
                        {r.targets.map((t) => t.name).join("  ·  ")}
                      </span>
                      <span>
                        {r.targets.length} server
                        {r.targets.length === 1 ? "" : "s"}
                      </span>
                      <ChevronRight />
                    </button>
                  ))}
                </section>
              )}
            </>
          ))}
      </main>
      {edit && (
        <ProfileEditor
          item={edit}
          close={() => setEdit(null)}
          save={saveProfile}
        />
      )}
      {remove && (
        <Modal title="Delete profile?" close={() => setRemove(null)}>
          <p>
            This removes {remove.name} from your profiles. Existing test history
            stays available.
          </p>
          <div className="actions">
            <button className="secondary" onClick={() => setRemove(null)}>
              Cancel
            </button>
            <button
              className="primary stop"
              onClick={() => {
                const next = custom.filter((t) => t.id !== remove.id);
                setCustom(next);
                persist("profiles", next);
                if (profile.id === remove.id) {
                  setProfile(DEMO);
                  setSample(true);
                  setRun(example());
                  setFocus(0);
                }
                setRemove(null);
              }}
            >
              Delete profile
            </button>
          </div>
        </Modal>
      )}
      {modal === "settings" && (
        <Preferences
          initial={opts}
          save={(o) => {
            setOpts(o);
            persist("options", o);
            setModal(null);
          }}
          close={() => setModal(null)}
        />
      )}
      {modal === "score" && (
        <Modal title="Quality score" close={() => setModal(null)}>
          <p>
            This comparison starts at 100. Each millisecond of P95 latency above
            30 costs 0.5 points. Each millisecond of jitter above 3 costs 1.5
            points. Each percentage point of loss costs 4 points.
          </p>
          <p>
            Scoring needs three probes and two adjacent replies. All timeouts
            score zero. The live score uses the latest 20 probes. The final
            score covers the whole test.
          </p>
          <p>
            ICMP filtering can affect these results. This score is an estimate
            and cannot predict performance inside a game.
          </p>
        </Modal>
      )}
    </>
  );
}
createRoot(document.getElementById("root")!).render(<App />);
