use gameroute_core::{demo, resolve};
use gameroute_storage::{default_db, describe_error};
mod monitor;

use clap::{Parser, Subcommand};
use gameroute_core::{Stop, Trace};
use gameroute_storage::{History, Run};
use monitor::Target;
use std::{
    io::{self, ErrorKind, Write},
    net::Ipv4Addr,
    path::{Path, PathBuf},
    process::ExitCode,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Parser)]
#[command(
    version,
    about = "Compare network latency, jitter and probe loss for gaming"
)]
struct Args {
    /// SQLite file. Defaults to the GameRoute folder in local user data
    #[arg(long, global = true, value_name = "FILE")]
    db: Option<PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(clap::Args)]
struct Options {
    /// Rolling window in completed probes per target (3-1000)
    #[arg(short, long, default_value_t=20, value_parser=clap::value_parser!(u32).range(3..=1000))]
    window: u32,
    /// Do not open or write a database
    #[arg(long, conflicts_with = "db")]
    no_history: bool,
}

#[derive(Subcommand)]
enum Command {
    /// Trace a single IPv4 destination, two probes per hop and at most 24 hops
    Trace { host: String },
    /// Compare up to eight distinct IPv4 destinations using concurrent ICMP probes
    Ping {
        /// Hostnames or IPv4 addresses, without schemes or ports
        #[arg(required=true,num_args=1..=8,value_name="HOST")]
        hosts: Vec<String>,
        /// Number of probes per host (1-100000). Ctrl+C ends the run early
        #[arg(short, long, default_value_t=20, value_parser=clap::value_parser!(u32).range(1..=100_000))]
        count: u32,
        /// Minimum gap between probe starts in ms (100-60000)
        #[arg(short, long, default_value_t=1000, value_parser=clap::value_parser!(u64).range(100..=60_000))]
        interval: u64,
        /// Reply deadline in ms (50-10000)
        #[arg(short, long, default_value_t=1000, value_parser=clap::value_parser!(u64).range(50..=10_000))]
        timeout: u64,
        #[command(flatten)]
        options: Options,
    },
    /// Send eight local UDP probes with a deliberate spike and one dropped reply
    Demo {
        /// Run a second, steadier local stream at the same time
        #[arg(long)]
        compare: bool,
        #[command(flatten)]
        options: Options,
    },
    /// Show recent local sessions or inspect each probe in one session
    History {
        /// Maximum number of complete session groups to list (1-100)
        #[arg(short,long,default_value_t=10,value_parser=clap::value_parser!(u32).range(1..=100))]
        limit: u32,
        /// Show the settings and raw observations for one run
        #[arg(long,conflicts_with="limit",value_parser=clap::value_parser!(i64).range(1..))]
        run: Option<i64>,
    },
}

fn database(custom: Option<&Path>, listing: bool) -> io::Result<(History, PathBuf)> {
    let path = match custom {
        Some(p) => p.to_owned(),
        None => default_db()?,
    };
    if listing && custom.is_some() && !path.try_exists()? {
        return Err(io::Error::new(
            ErrorKind::NotFound,
            format!(
                "no history file at {}. Check --db or run a test first.",
                path.display()
            ),
        ));
    }
    let store = History::open(&path).map_err(|e| {
        io::Error::other(format!(
            "cannot open GameRoute history at {}. {}",
            path.display(),
            describe_error(&e)
        ))
    })?;
    Ok((store, path))
}

fn run(args: Args) -> io::Result<ExitCode> {
    let mut out = io::stdout().lock();
    let mut targets = Vec::new();
    let mut traces = Vec::new();
    let (options, demo, requested, interval_ms, timeout_ms) = match args.command {
        Command::Trace { host } => {
            use gameroute_core::route::{trace, Outcome};
            let ip = resolve(&host)?;
            let stop = Arc::new(Stop::default());
            let signal = stop.clone();
            ctrlc::set_handler(move || signal.cancel()).map_err(io::Error::other)?;
            writeln!(out, "Route to {ip}  |  two probes per hop · RTT in ms")?;
            let result = trace(ip, &stop, |hop| {
                let samples = hop.probes.map(|p| {
                    p.map(|r| format!("{}  {:>7.2}", r.address, r.elapsed.as_secs_f64() * 1000.0))
                        .unwrap_or_else(|| "*".into())
                });
                writeln!(
                    out,
                    "{:>2}  {:<25}  {:<25}  {}",
                    hop.ttl,
                    samples[0],
                    samples[1],
                    hop.outcome().label()
                )
            });
            if stop.requested() {
                return Ok(ExitCode::from(130));
            }
            let end = result?;
            writeln!(
                out,
                "* means no reply. Intermediate RTTs include the return path."
            )?;
            return Ok(if end == Outcome::Reached {
                ExitCode::SUCCESS
            } else {
                writeln!(out, "Destination not confirmed.")?;
                ExitCode::FAILURE
            });
        }
        Command::History { limit, run } => {
            let (db, path) = database(args.db.as_deref(), true)?;
            writeln!(out, "GameRoute history  |  {}", path.display())?;
            monitor::history(&mut out, &db, run, limit)?;
            return Ok(ExitCode::SUCCESS);
        }
        Command::Ping {
            hosts,
            count,
            interval,
            timeout,
            options,
        } => {
            let mut unique = std::collections::HashSet::new();
            for host in hosts {
                let address = resolve(&host)?;
                if !unique.insert(address) {
                    return Err(io::Error::new(
                        ErrorKind::InvalidInput,
                        format!("duplicate IPv4 destination {address}"),
                    ));
                }
                targets.push(Target::Live(address));
                traces.push(Trace::new(host, address.to_string()));
            }
            (options, false, count, interval, timeout)
        }
        Command::Demo { compare, options } => {
            targets.push(Target::Local { steady: false });
            traces.push(Trace::new(
                "Variable".into(),
                Ipv4Addr::LOCALHOST.to_string(),
            ));
            if compare {
                targets.push(Target::Local { steady: true });
                traces.push(Trace::new("Steady".into(), Ipv4Addr::LOCALHOST.to_string()));
            }
            (
                options,
                true,
                demo::COUNT,
                demo::INTERVAL.as_millis() as u64,
                demo::TIMEOUT.as_millis() as u64,
            )
        }
    };
    let history = if options.no_history {
        None
    } else {
        Some(database(args.db.as_deref(), false)?)
    };
    let stop = Arc::new(Stop::default());
    let signal = stop.clone();
    ctrlc::set_handler(move || signal.cancel()).map_err(io::Error::other)?;
    let mut run = Run {
        started_utc: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(io::Error::other)?
            .as_secs() as i64,
        demo,
        requested,
        interval_ms,
        timeout_ms,
        window: options.window,
        interrupted: false,
        traces,
    };
    monitor::run(&mut out, &targets, &mut run, &stop)?;
    if let Some((mut db, path)) = history {
        let id = db.save(&run).map_err(|e| {
            io::Error::other(format!("could not save history. {}", describe_error(&e)))
        })?;
        writeln!(out, "\nSaved run #{id}  |  {}", path.display())?;
    }
    Ok(if run.interrupted {
        ExitCode::from(130)
    } else if run.traces.iter().any(|t| t.error.is_some()) {
        ExitCode::from(2)
    } else if run.traces.iter().all(|t| {
        t.observations
            .iter()
            .all(|o| o.sample == gameroute_core::Sample::Timeout)
    }) {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

fn main() -> ExitCode {
    match run(Args::parse()) {
        Ok(code) => code,
        Err(e) if e.kind() == ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("GameRoute error: {e}");
            ExitCode::from(2)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_ipv4_literals() {
        assert_eq!(resolve("127.0.0.1").unwrap(), Ipv4Addr::LOCALHOST);
    }

    #[test]
    fn rejects_wrong_address_types_and_urls() {
        for host in [
            "",
            "https://test",
            "host:123",
            "::1",
            "0.0.0.0",
            "224.0.0.1",
            "255.255.255.255",
        ] {
            assert_eq!(resolve(host).unwrap_err().kind(), ErrorKind::InvalidInput);
        }
    }
}
