//! SQLite history. A run and all its destinations are committed together.
use gameroute_core::{Observation, Sample, Trace};
use rusqlite::{params, Connection, Result, TransactionBehavior};
use std::{
    io,
    path::{Path, PathBuf},
    time::Duration,
};

pub struct History(Connection);

pub struct Run {
    pub started_utc: i64,
    pub demo: bool,
    pub requested: u32,
    pub interval_ms: u64,
    pub timeout_ms: u64,
    pub window: u32,
    pub interrupted: bool,
    pub traces: Vec<Trace>,
}

#[derive(Debug)]
pub struct Summary {
    pub id: i64,
    pub timestamp: String,
    pub started_utc: i64,
    pub demo: bool,
    pub requested: u32,
    pub interval_ms: u64,
    pub timeout_ms: u64,
    pub window: u32,
    pub interrupted: bool,
    pub slot: usize,
    pub name: String,
    pub address: String,
    pub error: Option<String>,
    pub sent: u64,
    pub received: u64,
    pub avg: Option<f64>,
    pub jitter: Option<f64>,
    pub p50: Option<f64>,
    pub p95: Option<f64>,
    pub p99: Option<f64>,
    pub score: Option<u8>,
}

impl Summary {
    pub fn loss_percent(&self) -> Option<f64> {
        (self.sent > 0).then(|| 100.0 * (self.sent - self.received) as f64 / self.sent as f64)
    }
}

/// Explain failures consistently across the desktop and CLI without risking the file.
pub fn describe_error(error: &rusqlite::Error) -> String {
    use rusqlite::ErrorCode::*;
    if matches!(error, rusqlite::Error::InvalidQuery) {
        return "This file is not a supported GameRoute database. Choose a new path or use the matching version of GameRoute.".into();
    }
    match error.sqlite_error_code() {
        Some(DatabaseBusy | DatabaseLocked) => "History is busy. Close other database writers and try again.".into(),
        Some(DatabaseCorrupt | NotADatabase) => "History is unreadable. Keep the original file and choose a new database or restore a backup.".into(),
        Some(DiskFull) => "There is no space for history. Free some disk space and try again.".into(),
        Some(CannotOpen | ReadOnly | PermissionDenied) => "Check that the parent folder exists and that you can write to it.".into(),
        _ => error.to_string(),
    }
}

impl History {
    pub fn open(path: &Path) -> Result<Self> {
        let conn = Connection::open(path)?;
        Self::initialize(conn)
    }

    fn initialize(mut conn: Connection) -> Result<Self> {
        conn.busy_timeout(Duration::from_secs(5))?;
        conn.pragma_update(None, "foreign_keys", true)?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let app_id: i64 = tx.query_row("PRAGMA application_id", [], |r| r.get(0))?;
        let version: i64 = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        let objects: i64 = tx.query_row("SELECT count(*) FROM sqlite_schema", [], |r| r.get(0))?;
        match (app_id, version, objects) {
            (0, 0, 0) => tx.execute_batch(include_str!("schema.sql"))?,
            (0x47525445, 1, _) => (),
            _ => return Err(rusqlite::Error::InvalidQuery),
        }
        tx.commit()?;
        Ok(Self(conn))
    }

    pub fn save(&mut self, run: &Run) -> Result<i64> {
        let tx = self.0.transaction()?;
        tx.execute(
            "INSERT INTO runs(started_utc,demo,requested,interval_ms,timeout_ms,window,interrupted)
             VALUES(?,?,?,?,?,?,?)",
            params![
                run.started_utc,
                run.demo,
                run.requested,
                run.interval_ms,
                run.timeout_ms,
                run.window,
                run.interrupted
            ],
        )?;
        let id = tx.last_insert_rowid();
        {
            let mut insert_target=tx.prepare(
                "INSERT INTO targets(run_id,slot,name,address,error,sent,received,avg_ms,jitter_ms,p50_ms,p95_ms,p99_ms,score)
                 VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?)")?;
            let mut insert_sample=tx.prepare(
                "INSERT INTO observations(run_id,slot,sequence,elapsed_ms,rtt_ns) VALUES(?,?,?,?,?)")?;
            for (slot, trace) in run.traces.iter().enumerate() {
                let report = trace.report();
                let stats = &report.stats;
                insert_target.execute(params![
                    id,
                    slot,
                    trace.name,
                    trace.address,
                    trace.error,
                    stats.sent(),
                    stats.received(),
                    stats.rtt_ms().map(|(_, mean, _)| mean),
                    stats.jitter_ms(),
                    report.p50,
                    report.p95,
                    report.p99,
                    report.score
                ])?;
                for (index, obs) in trace.observations.iter().enumerate() {
                    let rtt_ns = match obs.sample {
                        Sample::Reply(d) => Some(
                            u64::try_from(d.as_nanos())
                                .map_err(|_| rusqlite::Error::InvalidQuery)?,
                        ),
                        Sample::Timeout => None,
                    };
                    insert_sample.execute(params![id, slot, index + 1, obs.elapsed_ms, rtt_ns])?;
                }
            }
        }
        tx.commit()?;
        Ok(id)
    }

    /// Limit whole runs, never individual targets within a comparison.
    pub fn summaries(&self, id: Option<i64>, limit: u32) -> Result<Vec<Summary>> {
        let mut stmt=self.0.prepare(
            "WITH selected AS (
                SELECT * FROM runs WHERE (?1 IS NULL OR id=?1) ORDER BY id DESC LIMIT ?2
             )
             SELECT r.id,datetime(r.started_utc,'unixepoch'),r.demo,r.requested,r.interval_ms,r.timeout_ms,
                    r.window,r.interrupted,t.slot,t.name,t.address,t.error,t.sent,t.received,
                    t.avg_ms,t.jitter_ms,t.p50_ms,t.p95_ms,t.p99_ms,t.score,r.started_utc
             FROM selected r JOIN targets t ON t.run_id=r.id ORDER BY r.id DESC,t.slot")?;
        let rows = stmt.query_map(params![id, limit], |r| {
            // Reject inconsistent externally edited rows before computing loss or rendering a slot.
            if r.get::<_, usize>(8)? >= 8 || r.get::<_, u64>(13)? > r.get::<_, u64>(12)? {
                return Err(rusqlite::Error::InvalidQuery);
            }
            Ok(Summary {
                id: r.get(0)?,
                timestamp: r.get(1)?,
                started_utc: r.get(20)?,
                demo: r.get(2)?,
                requested: r.get(3)?,
                interval_ms: r.get(4)?,
                timeout_ms: r.get(5)?,
                window: r.get(6)?,
                interrupted: r.get(7)?,
                slot: r.get(8)?,
                name: r.get(9)?,
                address: r.get(10)?,
                error: r.get(11)?,
                sent: r.get(12)?,
                received: r.get(13)?,
                avg: r.get(14)?,
                jitter: r.get(15)?,
                p50: r.get(16)?,
                p95: r.get(17)?,
                p99: r.get(18)?,
                score: r.get(19)?,
            })
        })?;
        rows.collect()
    }

    pub fn observations(&self, id: i64, slot: usize) -> Result<Vec<Observation>> {
        let mut stmt=self.0.prepare(
            "SELECT elapsed_ms,rtt_ns FROM observations WHERE run_id=? AND slot=? ORDER BY sequence")?;
        let rows = stmt.query_map(params![id, slot], |r| {
            let ns: Option<u64> = r.get(1)?;
            Ok(Observation {
                elapsed_ms: r.get(0)?,
                sample: ns.map_or(Sample::Timeout, |n| Sample::Reply(Duration::from_nanos(n))),
            })
        })?;
        rows.collect()
    }
}

/// Shared user-data location for the desktop and CLI.
pub fn default_db() -> io::Result<PathBuf> {
    let var = |key: &str| {
        std::env::var_os(key)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    #[cfg(windows)]
    let base = var("LOCALAPPDATA");
    #[cfg(not(windows))]
    let base = var("XDG_DATA_HOME")
        .filter(|path| path.is_absolute())
        .or_else(|| var("HOME").map(|p| p.join(".local/share")));
    let dir = base
        .ok_or_else(|| {
            io::Error::other("cannot locate the user data directory. Use --db FILE or --no-history")
        })?
        .join("GameRoute");
    std::fs::create_dir_all(&dir)?;
    Ok(dir.join("history.sqlite3"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> History {
        History::initialize(Connection::open_in_memory().unwrap()).unwrap()
    }

    fn example() -> Run {
        let mut a = Trace::new("A's host".into(), "127.0.0.1".into());
        for (i, sample) in [
            Sample::Reply(Duration::ZERO),
            Sample::Reply(Duration::from_nanos(999_999)),
            Sample::Timeout,
        ]
        .into_iter()
        .enumerate()
        {
            a.observations.push(Observation {
                elapsed_ms: i as u64 * 200,
                sample,
            });
        }
        let mut b = Trace::new("B".into(), "127.0.0.2".into());
        b.error = Some("offline".into());
        Run {
            started_utc: 0,
            demo: true,
            requested: 8,
            interval_ms: 200,
            timeout_ms: 100,
            window: 5,
            interrupted: true,
            traces: vec![a, b],
        }
    }

    #[test]
    fn preserves_raw_timing_zero_timeout_and_failure() {
        let mut db = db();
        let run = example();
        let id = db.save(&run).unwrap();
        let saved = db.summaries(Some(id), 1).unwrap();
        assert_eq!(saved.len(), 2);
        assert_eq!(saved[0].timestamp, "1970-01-01 00:00:00");
        assert!(saved[0].interrupted);
        assert_eq!(saved[0].name, "A's host");
        assert_eq!(saved[0].p95, run.traces[0].report().p95);
        assert_eq!(saved[1].error.as_deref(), Some("offline"));
        assert_eq!(saved[1].loss_percent(), None);
        assert_eq!(db.observations(id, 0).unwrap(), run.traces[0].observations);
    }

    #[test]
    fn recent_limit_keeps_every_target_from_latest_run() {
        let mut db = db();
        db.save(&example()).unwrap();
        let latest = db.save(&example()).unwrap();
        let recent = db.summaries(None, 1).unwrap();
        assert_eq!(recent.len(), 2);
        assert!(recent.iter().all(|r| r.id == latest));
        assert!(db.summaries(Some(999), 1).unwrap().is_empty());
    }

    #[test]
    fn failed_sample_insert_rolls_back_entire_run() {
        let mut db = db();
        let mut run = example();
        run.traces[0].observations[1].elapsed_ms = u64::MAX;
        assert!(db.save(&run).is_err());
        let n: i64 =
            db.0.query_row("SELECT count(*) FROM runs", [], |r| r.get(0))
                .unwrap();
        assert_eq!(n, 0);
    }

    #[test]
    fn bad_counts_are_reported_instead_of_underflowing() {
        let mut db = db();
        db.save(&example()).unwrap();
        db.0.execute("UPDATE targets SET received=sent+1", [])
            .unwrap();
        let err = db.summaries(None, 1).unwrap_err();
        assert!(describe_error(&err).contains("supported GameRoute database"));
    }

    #[test]
    fn unrelated_databases_are_rejected() {
        let c = Connection::open_in_memory().unwrap();
        c.execute("CREATE TABLE unrelated (name TEXT)", []).unwrap();
        assert!(History::initialize(c).is_err());
    }
}
