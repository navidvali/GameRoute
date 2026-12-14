use gameroute_core::{
    demo::Demo, measure_all, resolve, Event, IcmpProbe, Observation, Report, Sample, Stop, Trace,
};
use gameroute_storage::{default_db, describe_error, History, Run, Summary};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    io,
    net::Ipv4Addr,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

#[derive(Deserialize)]
pub struct Destination {
    name: String,
    host: String,
}

#[derive(Deserialize)]
pub struct Request {
    demo: bool,
    targets: Vec<Destination>,
    count: u32,
    interval: u64,
    timeout: u64,
    save: bool,
}

#[derive(Serialize)]
pub struct Metrics {
    avg: Option<f64>,
    jitter: Option<f64>,
    loss: Option<f64>,
    p50: Option<f64>,
    p95: Option<f64>,
    p99: Option<f64>,
    score: Option<u8>,
}
impl From<Report> for Metrics {
    fn from(r: Report) -> Self {
        Self {
            avg: r.stats.rtt_ms().map(|v| v.1),
            jitter: r.stats.jitter_ms(),
            loss: r.stats.loss_percent(),
            p50: r.p50,
            p95: r.p95,
            p99: r.p99,
            score: r.score,
        }
    }
}
impl From<&Summary> for Metrics {
    fn from(r: &Summary) -> Self {
        Self {
            avg: r.avg,
            jitter: r.jitter,
            loss: r.loss_percent(),
            p50: r.p50,
            p95: r.p95,
            p99: r.p99,
            score: r.score,
        }
    }
}

type Point = (u64, Option<f64>);
fn point(obs: &Observation) -> Point {
    (
        obs.elapsed_ms,
        match obs.sample {
            Sample::Reply(d) => Some(d.as_secs_f64() * 1000.0),
            Sample::Timeout => None,
        },
    )
}

#[derive(Serialize)]
pub struct Series {
    name: String,
    address: String,
    points: Vec<Point>,
    stats: Metrics,
    error: Option<String>,
    sent: u64,
}

#[derive(Serialize)]
pub struct Recent {
    id: Option<i64>,
    started: i64,
    demo: bool,
    interrupted: bool,
    count: u32,
    interval: u64,
    targets: Vec<Series>,
    warning: Option<String>,
}

#[derive(Clone, Serialize)]
pub struct Tick {
    index: usize,
    sample: Option<Point>,
    error: Option<String>,
    address: String,
}

fn db() -> Result<History, String> {
    let path = default_db().map_err(|e| e.to_string())?;
    History::open(&path).map_err(|e| {
        format!(
            "Cannot open history at {}. {}",
            path.display(),
            describe_error(&e)
        )
    })
}

// A test never contacts an external host in demo mode. Each variable delay
// is applied to an actual socket exchange on loopback.
enum Path {
    Remote(Ipv4Addr),
    Demo(usize),
}
type Probe = Box<dyn FnMut(u32) -> io::Result<Sample>>;
fn open(path: &Path, timeout: u64) -> io::Result<Probe> {
    match *path {
        Path::Remote(ip) => {
            let mut icmp = IcmpProbe::new(ip)?;
            Ok(Box::new(move |seq| {
                icmp.measure(seq, Duration::from_millis(timeout))
            }))
        }
        Path::Demo(i) => {
            let local = Demo::new(false)?;
            Ok(Box::new(move |seq| {
                let noise = (seq * 31 + seq * seq * 17 + 13 * i as u32) % 13;
                let delay = match i {
                    0 => Some(19 + noise / 2 + if seq % 29 == 0 { 13 } else { 0 }),
                    1 => Some(33 + noise + if seq % 24 == 0 { 16 } else { 0 }),
                    _ if seq % 41 == 0 => None,
                    _ => Some(46 + noise + if seq % 17 == 0 { 28 } else { 0 }),
                };
                local.echo(seq, delay.map(u64::from))
            }))
        }
    }
}

fn prepare(req: &Request) -> Result<(Vec<Path>, Vec<Trace>), String> {
    if !(1..=8).contains(&req.targets.len())
        || !(3..=600).contains(&req.count)
        || !(250..=5000).contains(&req.interval)
        || !(200..=5000).contains(&req.timeout)
    {
        return Err("Invalid test settings.".into());
    }
    let mut seen = HashSet::new();
    let mut paths = Vec::new();
    let mut traces = Vec::new();
    for (i, target) in req.targets.iter().enumerate() {
        let name = target.name.trim();
        if name.is_empty()
            || name.chars().count() > 48
            || name.chars().any(char::is_control)
            || target.host.len() > 253
        {
            return Err("Check the server name and hostname.".into());
        }
        let ip = if req.demo {
            Ipv4Addr::LOCALHOST
        } else {
            resolve(target.host.trim()).map_err(|e| {
                format!(
                    "Server {name} ({}) failed validation or lookup. {e}",
                    target.host
                )
            })?
        };
        if !req.demo && !seen.insert(ip) {
            return Err(format!("Server {name} resolves to {ip}, which is already in this profile. Choose a different address."));
        }
        paths.push(if req.demo {
            Path::Demo(i)
        } else {
            Path::Remote(ip)
        });
        traces.push(Trace::new(name.into(), ip.to_string()));
    }
    Ok((paths, traces))
}

pub fn execute(
    req: Request,
    stop: &Stop,
    mut send: impl FnMut(Tick) -> io::Result<()>,
) -> Result<Recent, String> {
    let (paths, mut traces) = prepare(&req)?;
    let started = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_secs() as i64;
    measure_all(
        &paths,
        req.count,
        Duration::from_millis(req.interval),
        stop,
        |dest| open(dest, req.timeout),
        |index, event| {
            let t = &mut traces[index];
            let sample = match event {
                Event::Measured(obs) => {
                    t.observations.push(obs);
                    Some(point(&obs))
                }
                Event::Failed(err) => {
                    t.error = Some(err.to_string());
                    None
                }
            };
            send(Tick {
                index,
                sample,
                error: t.error.clone(),
                address: t.address.clone(),
            })
        },
    )
    .map_err(|e| e.to_string())?;
    let run = Run {
        started_utc: started,
        demo: req.demo,
        requested: req.count,
        interval_ms: req.interval,
        timeout_ms: if req.demo { 200 } else { req.timeout },
        window: 20,
        interrupted: stop.requested(),
        traces,
    };
    let mut warning = None;
    let id = if req.save {
        match db().and_then(|mut conn| conn.save(&run).map_err(|e| describe_error(&e))) {
            Ok(id) => Some(id),
            Err(e) => {
                warning = Some(format!("Results were not saved. {e}"));
                None
            }
        }
    } else {
        None
    };
    let targets = run
        .traces
        .into_iter()
        .map(|t| Series {
            stats: t.report().into(),
            sent: t.observations.len() as u64,
            points: t.observations.iter().map(point).collect(),
            name: t.name,
            address: t.address,
            error: t.error,
        })
        .collect();
    Ok(Recent {
        id,
        started,
        demo: run.demo,
        interrupted: run.interrupted,
        count: run.requested,
        interval: run.interval_ms,
        targets,
        warning,
    })
}

pub fn read(id: Option<i64>) -> Result<Vec<Recent>, String> {
    read_db(&db()?, id)
}

fn read_db(store: &History, id: Option<i64>) -> Result<Vec<Recent>, String> {
    let mut runs: Vec<Recent> = Vec::new();
    for r in store.summaries(id, 100).map_err(|e| e.to_string())? {
        if runs.last().and_then(|s| s.id) != Some(r.id) {
            runs.push(Recent {
                id: Some(r.id),
                started: r.started_utc,
                demo: r.demo,
                interrupted: r.interrupted,
                count: r.requested,
                interval: r.interval_ms,
                targets: Vec::new(),
                warning: None,
            });
        }
        let points = if id.is_some() {
            store
                .observations(r.id, r.slot)
                .map_err(|e| e.to_string())?
                .iter()
                .map(point)
                .collect()
        } else {
            Vec::new()
        };
        runs.last_mut().unwrap().targets.push(Series {
            stats: (&r).into(),
            name: r.name,
            address: r.address,
            error: r.error,
            sent: r.sent,
            points,
        });
    }
    Ok(runs)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn request() -> Request {
        Request {
            demo: true,
            count: 3,
            interval: 250,
            timeout: 500,
            save: false,
            targets: (0..3)
                .map(|i| Destination {
                    name: format!("Region {i}"),
                    host: "invalid.example".into(),
                })
                .collect(),
        }
    }

    #[test]
    fn live_targets_are_validated_before_launch() {
        let mut r = request();
        r.demo = false;
        for t in &mut r.targets {
            t.host = "127.0.0.1".into();
        }
        assert!(matches!(prepare(&r),Err(e) if e.contains("Region 1") && e.contains("already")));
        r.targets.truncate(1);
        assert!(prepare(&r).is_ok());
        r.targets[0].host = "https://example.org".into();
        assert!(matches!(prepare(&r),Err(e) if e.contains("Region 0")));
        r.count = 999;
        assert!(prepare(&r).is_err());
    }

    #[test]
    fn loopback_streams_all_samples_without_saving() {
        let mut counts = [0; 3];
        let run = execute(request(), &Stop::default(), |tick| {
            assert!(tick.sample.is_some());
            counts[tick.index] += 1;
            Ok(())
        })
        .unwrap();
        assert_eq!(counts, [3, 3, 3]);
        assert!(run.id.is_none());
        assert!(run
            .targets
            .iter()
            .all(|t| t.address == "127.0.0.1" && t.points.len() == 3 && t.stats.score.is_some()));
    }

    #[test]
    fn stopped_run_preserves_partial_trace() {
        let stop = Stop::default();
        let run = execute(request(), &stop, |_| {
            stop.cancel();
            Ok(())
        })
        .unwrap();
        assert!(run.interrupted);
        assert!(run.targets.iter().any(|t| t.sent > 0));
        assert!(run.targets.iter().all(|t| t.sent < 3));
    }

    #[test]
    fn history_reads_week_two_schema_with_timeouts() {
        let mut store = History::open(std::path::Path::new(":memory:")).unwrap();
        let mut t = Trace::new("local".into(), "127.0.0.1".into());
        t.observations.push(Observation {
            elapsed_ms: 200,
            sample: Sample::Timeout,
        });
        let run = Run {
            started_utc: 123,
            demo: false,
            requested: 1,
            interval_ms: 500,
            timeout_ms: 200,
            window: 20,
            interrupted: false,
            traces: vec![t],
        };
        let id = store.save(&run).unwrap();
        let list = read_db(&store, None).unwrap();
        assert_eq!(list[0].started, 123);
        assert!(list[0].targets[0].points.is_empty());
        let full = read_db(&store, Some(id)).unwrap();
        assert_eq!(full[0].targets[0].points, vec![(200, None)]);
    }
}
