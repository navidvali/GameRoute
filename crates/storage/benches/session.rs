//! Local CPU and storage benchmark. It never contacts game servers.
use gameroute_core::{Observation, Sample, Trace};
use gameroute_storage::{History, Run};
use std::{
    hint::black_box,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const SAMPLES: usize = 31;

fn fixture() -> Run {
    let traces = (0..8)
        .map(|slot| {
            let mut trace = Trace::new(format!("Server {slot}"), format!("127.0.0.{}", slot + 1));
            for i in 0..600_u64 {
                let sample = if (i + slot) % 53 == 0 {
                    Sample::Timeout
                } else {
                    Sample::Reply(Duration::from_micros(
                        15_000 + (i * 7919 + slot * 503) % 33_337,
                    ))
                };
                trace.observations.push(Observation {
                    elapsed_ms: i * 500,
                    sample,
                });
            }
            trace
        })
        .collect();
    Run {
        started_utc: 1_700_000_000,
        demo: true,
        requested: 600,
        interval_ms: 500,
        timeout_ms: 1000,
        window: 20,
        interrupted: false,
        traces,
    }
}

fn measure(label: &str, batch: u32, mut op: impl FnMut()) {
    for _ in 0..3 {
        op();
    }
    let mut us = Vec::with_capacity(SAMPLES);
    for _ in 0..SAMPLES {
        let start = Instant::now();
        for _ in 0..batch {
            op();
        }
        us.push(start.elapsed().as_secs_f64() * 1e6 / f64::from(batch));
    }
    us.sort_by(f64::total_cmp);
    let p95 = us[(95 * SAMPLES).div_ceil(100) - 1];
    println!(
        "{label},{SAMPLES},{batch},{:.3},{:.3}",
        us[SAMPLES / 2],
        p95
    );
}

fn main() {
    let data = fixture();
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let folder =
        std::env::temp_dir().join(format!("gameroute-bench-{}-{stamp}", std::process::id()));
    std::fs::create_dir(&folder).unwrap();
    let path = folder.join("bench.sqlite3");
    let mut db = History::open(&path).expect("create temporary benchmark database");
    let mut id = db.save(&data).unwrap();
    assert_eq!(db.observations(id, 0).unwrap(), data.traces[0].observations);
    println!("operation,samples,operations_per_sample,median_us,p95_us");
    measure("rolling_20", 5000, || {
        black_box(black_box(&data.traces[0]).rolling(20));
    });
    measure("report_600", 100, || {
        black_box(black_box(&data.traces[0]).report());
    });
    measure("save_8x600", 1, || {
        id = db.save(black_box(&data)).unwrap();
    });
    measure("list_last_10", 5, || {
        let rows = db.summaries(None, 10).unwrap();
        assert_eq!(rows.len(), 80);
        black_box(rows);
    });
    measure("read_8x600", 1, || {
        let mut count = 0;
        for i in 0..8 {
            count += black_box(db.observations(id, i).unwrap()).len();
        }
        assert_eq!(count, 4800);
    });
    drop(db);
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(folder).unwrap();
}
