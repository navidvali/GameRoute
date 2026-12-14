use crate::demo;
use gameroute_core::{measure_all, Event, IcmpProbe, Sample, Stop, Trace};
use gameroute_storage::{History, Run};
use std::{
    io::{self, Write},
    net::Ipv4Addr,
    time::Duration,
};

pub enum Target {
    Live(Ipv4Addr),
    Local { steady: bool },
}

type Probe = Box<dyn FnMut(u32) -> io::Result<Sample>>;

impl Target {
    fn open(&self, timeout: Duration) -> io::Result<Probe> {
        match *self {
            Self::Live(ip) => {
                let mut probe = IcmpProbe::new(ip)?;
                Ok(Box::new(move |seq| probe.measure(seq, timeout)))
            }
            Self::Local { steady } => {
                let demo = demo::Demo::new(steady)?;
                Ok(Box::new(move |seq| demo.measure(seq)))
            }
        }
    }
}

pub fn run(out: &mut impl Write, targets: &[Target], run: &mut Run, stop: &Stop) -> io::Result<()> {
    let mode = if run.demo {
        "DEMO  UDP loopback  |  spike #4 and loss #5 on A"
    } else {
        "ICMPv4"
    };
    writeln!(out, "GameRoute  |  {mode}")?;
    writeln!(
        out,
        "{} probes per target  |  interval {} ms  |  timeout {} ms  |  Ctrl+C to finish",
        run.requested, run.interval_ms, run.timeout_ms
    )?;
    for (index, t) in run.traces.iter().enumerate() {
        writeln!(out, "  {}  {} ({})", key(index), t.name, t.address)?;
    }
    writeln!(
        out,
        "\nRolling window of {} probes  |  times in ms",
        run.window
    )?;
    writeln!(
        out,
        "{:>6} {:>9} {:>3} {:>9} {:>9} {:>9} {:>9} {:>8} {:>6}",
        "Probe", "RTT", "To", "Avg", "P95", "P99", "Jitter", "Loss", "Score"
    )?;
    let timeout = Duration::from_millis(run.timeout_ms);
    measure_all(
        targets,
        run.requested,
        Duration::from_millis(run.interval_ms),
        stop,
        |target| target.open(timeout),
        |i, event| {
            let trace = &mut run.traces[i];
            match event {
                Event::Failed(e) => {
                    trace.error = Some(e.to_string());
                    writeln!(out, "  {}  Error: {e}", key(i))?;
                }
                Event::Measured(point) => {
                    trace.observations.push(point);
                    let report = trace.rolling(run.window as usize);
                    let stats = &report.stats;
                    writeln!(
                        out,
                        "{:>6} {:>9} {:>3} {:>9} {:>9} {:>9} {:>9} {:>8} {:>6}",
                        trace.observations.len(),
                        rtt(point.sample),
                        key(i),
                        ms(stats.rtt_ms().map(|v| v.1)),
                        ms(report.p95),
                        ms(report.p99),
                        ms(stats.jitter_ms()),
                        percent(stats.loss_percent()),
                        score(report.score)
                    )?;
                }
            }
            out.flush()
        },
    )?;
    run.interrupted = stop.requested();
    writeln!(
        out,
        "\nFull run{}",
        if run.interrupted {
            " (interrupted)"
        } else {
            ""
        }
    )?;
    for (i, t) in run.traces.iter().enumerate() {
        writeln!(out, "\n{}  {}", key(i), t.name)?;
        summary(out, t)?;
    }
    Ok(())
}

fn key(i: usize) -> char {
    (b'A' + i as u8) as char
}
fn ms(value: Option<f64>) -> String {
    value.map_or_else(|| "n/a".into(), |n| format!("{n:.2}"))
}
fn score(value: Option<u8>) -> String {
    value.map_or_else(|| "n/a".into(), |n| n.to_string())
}
fn percent(value: Option<f64>) -> String {
    value.map_or_else(|| "n/a".into(), |n| format!("{n:.1}%"))
}
fn rtt(value: Sample) -> String {
    match value {
        Sample::Timeout => "timeout".into(),
        Sample::Reply(d) => ms(Some(d.as_secs_f64() * 1000.0)),
    }
}

fn summary(out: &mut impl Write, trace: &Trace) -> io::Result<()> {
    let report = trace.report();
    let s = &report.stats;
    if let Some(error) = &trace.error {
        writeln!(out, "Stopped: {error}")?;
    }
    if s.sent() == 0 {
        return writeln!(out, "No completed probes.");
    }
    writeln!(
        out,
        "{} sent, {} received, {} lost ({})",
        s.sent(),
        s.received(),
        s.lost(),
        percent(s.loss_percent())
    )?;
    if let Some((min, avg, max)) = s.rtt_ms() {
        writeln!(out, "RTT min/avg/max (ms)   {min:.2} / {avg:.2} / {max:.2}")?;
        writeln!(
            out,
            "P50/P95/P99 (ms)       {} / {} / {}",
            ms(report.p50),
            ms(report.p95),
            ms(report.p99)
        )?;
        writeln!(out, "Mean jitter (ms)       {}", ms(s.jitter_ms()))?;
    } else {
        writeln!(
            out,
            "No replies. The host may block ICMP or the deadline may be too short."
        )?;
    }
    writeln!(out, "Quality (0-100)        {}", score(report.score))
}

pub fn history(out: &mut impl Write, db: &History, id: Option<i64>, limit: u32) -> io::Result<()> {
    let rows = db.summaries(id, limit).map_err(io::Error::other)?;
    if rows.is_empty() {
        return match id {
            Some(id) => Err(io::Error::other(format!("no saved run #{id}"))),
            None => writeln!(out, "No saved runs yet."),
        };
    }
    let mut previous = None;
    for row in rows {
        if previous != Some(row.id) {
            previous = Some(row.id);
            writeln!(
                out,
                "\n#{}  {} UTC  |  {}{}",
                row.id,
                row.timestamp,
                if row.demo { "DEMO" } else { "ICMPv4" },
                if row.interrupted {
                    "  |  interrupted"
                } else {
                    ""
                }
            )?;
            if id.is_some() {
                writeln!(
                    out,
                    "{} requested per target  |  interval {} ms  |  timeout {} ms  |  window {}",
                    row.requested, row.interval_ms, row.timeout_ms, row.window
                )?;
            }
        }
        writeln!(
            out,
            "  {}  {} ({})  |  {}/{} replies  |  loss {}  |  score {}",
            key(row.slot),
            row.name,
            row.address,
            row.received,
            row.sent,
            percent(row.loss_percent()),
            score(row.score)
        )?;
        writeln!(
            out,
            "     Avg {}  |  Jitter {}  |  P50 {}  P95 {}  P99 {} ms",
            ms(row.avg),
            ms(row.jitter),
            ms(row.p50),
            ms(row.p95),
            ms(row.p99)
        )?;
        if let Some(error) = row.error {
            writeln!(out, "     Stopped: {error}")?;
        }
        if id.is_some() {
            let observations = db
                .observations(row.id, row.slot)
                .map_err(io::Error::other)?;
            writeln!(
                out,
                "     {:>6} {:>12} {:>10}",
                "Probe", "Elapsed ms", "RTT ms"
            )?;
            for (seq, point) in observations.iter().enumerate() {
                writeln!(
                    out,
                    "     {:>6} {:>12} {:>10}",
                    seq + 1,
                    point.elapsed_ms,
                    rtt(point.sample)
                )?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use gameroute_core::Observation;

    fn output(samples: &[Sample], error: Option<&str>) -> String {
        let mut trace = Trace::new("test".into(), "127.0.0.1".into());
        trace.error = error.map(String::from);
        trace.observations = samples
            .iter()
            .map(|&sample| Observation {
                elapsed_ms: 0,
                sample,
            })
            .collect();
        let mut out = Vec::new();
        summary(&mut out, &trace).unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn loss_is_reported_without_fake_latency() {
        let text = output(&[Sample::Timeout; 3], None);
        assert!(text.contains("3 lost (100.0%)"));
        assert!(!text.contains("RTT min"));
        assert!(text.contains("Quality (0-100)        0"));
    }

    #[test]
    fn error_stops_run_without_counting_as_loss() {
        let text = output(&[Sample::Reply(Duration::ZERO)], Some("offline"));
        assert!(text.contains("Stopped: offline"));
        assert!(text.contains("1 sent, 1 received, 0 lost"));
    }

    #[test]
    fn partial_summary_includes_last_completed_probe() {
        let text = output(
            &[
                Sample::Reply(Duration::from_millis(1)),
                Sample::Reply(Duration::from_millis(2)),
            ],
            None,
        );
        assert!(text.contains("1.00 / 1.50 / 2.00"));
        assert!(text.contains("Quality (0-100)        n/a"));
    }
}
