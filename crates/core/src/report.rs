use crate::{Sample, Stats};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Observation {
    /// Milliseconds since the common start of the run, measured on a monotonic clock.
    pub elapsed_ms: u64,
    pub sample: Sample,
}

#[derive(Debug)]
pub struct Trace {
    pub name: String,
    pub address: String,
    pub observations: Vec<Observation>,
    pub error: Option<String>,
}

impl Trace {
    pub fn new(name: String, address: String) -> Self {
        Self {
            name,
            address,
            observations: Vec::new(),
            error: None,
        }
    }

    pub fn report(&self) -> Report {
        Report::from_observations(&self.observations)
    }

    /// Timeouts occupy a slot too. The first RTT has no predecessor in this window.
    pub fn rolling(&self, window: usize) -> Report {
        let start = self.observations.len().saturating_sub(window);
        Report::from_observations(&self.observations[start..])
    }
}

#[derive(Debug)]
pub struct Report {
    pub stats: Stats,
    pub p50: Option<f64>,
    pub p95: Option<f64>,
    pub p99: Option<f64>,
    pub score: Option<u8>,
}

impl Report {
    pub fn from_observations(observations: &[Observation]) -> Self {
        let mut stats = Stats::default();
        let mut times = Vec::with_capacity(observations.len());
        for point in observations {
            stats.record(point.sample);
            if let Sample::Reply(d) = point.sample {
                times.push(d);
            }
        }
        times.sort_unstable();
        // Nearest rank, using only successful replies. Never interpolate a timeout.
        let percentile = |p: usize| {
            (!times.is_empty()).then(|| {
                let rank = (p * times.len()).div_ceil(100);
                times[rank - 1].as_secs_f64() * 1000.0
            })
        };
        let p95 = percentile(95);
        Self {
            score: quality(&stats, p95),
            stats,
            p50: percentile(50),
            p95,
            p99: percentile(99),
        }
    }
}

/// Heuristic for comparable observations, not a prediction of game performance.
fn quality(stats: &Stats, p95: Option<f64>) -> Option<u8> {
    if stats.sent() < 3 {
        return None;
    }
    if stats.received() == 0 {
        return Some(0);
    }
    let latency = (p95? - 30.0).max(0.0) * 0.5;
    let variation = (stats.jitter_ms()? - 3.0).max(0.0) * 1.5;
    let loss = stats.loss_percent()? * 4.0;
    Some(
        (100.0 - latency - variation - loss)
            .clamp(0.0, 100.0)
            .round() as u8,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn trace(ms: impl IntoIterator<Item = i32>) -> Trace {
        let mut t = Trace::new("direct".into(), "127.0.0.1".into());
        for n in ms {
            let sample = if n < 0 {
                Sample::Timeout
            } else {
                Sample::Reply(Duration::from_millis(n as u64))
            };
            t.observations.push(Observation {
                elapsed_ms: 0,
                sample,
            });
        }
        t
    }

    #[test]
    fn nearest_rank_is_exact_for_unsorted_inputs_and_loss() {
        let t = trace((1..=100).rev().chain([-1, -1]));
        let r = t.report();
        assert_eq!((r.p50, r.p95, r.p99), (Some(50.0), Some(95.0), Some(99.0)));
        assert_eq!(r.stats.lost(), 2);
        let pair = trace([9, 3]).report();
        assert_eq!(
            (pair.p50, pair.p95, pair.p99),
            (Some(3.0), Some(9.0), Some(9.0))
        );
    }

    #[test]
    fn window_evicts_spikes_timeouts_and_boundary_pairs() {
        let t = trace([900, -1, 80, 10, 12, 10]);
        let w = t.rolling(3);
        assert_eq!(w.stats.sent(), 3);
        assert_eq!(w.stats.lost(), 0);
        assert_eq!(w.stats.jitter_ms(), Some(2.0));
        assert_eq!(w.p95, Some(12.0));
        assert_eq!(w.score, Some(100));
        assert_eq!(t.report().p95, Some(900.0));
        assert_eq!(t.rolling(100).stats.sent(), 6);
    }

    #[test]
    fn timeouts_take_window_slots_and_split_jitter_pairs() {
        let r = trace([20, 21, 22, -1, 35]).rolling(3);
        assert_eq!((r.stats.sent(), r.stats.received()), (3, 2));
        assert_eq!(r.stats.jitter_ms(), None);
        assert_eq!(r.score, None);
    }

    #[test]
    fn missing_data_is_not_perfect_quality() {
        assert_eq!(trace([]).report().score, None);
        assert_eq!(trace([10, 10]).report().score, None);
        let r = trace([-1, -1, -1]).report();
        assert_eq!((r.p50, r.p95, r.p99, r.score), (None, None, None, Some(0)));
    }

    #[test]
    fn quality_accounts_for_latency_jitter_and_loss() {
        assert_eq!(trace([10, 10, 10]).report().score, Some(100));
        assert_eq!(trace([90, 90, 90]).report().score, Some(70));
        assert_eq!(trace([10, 21, 10]).report().score, Some(88));
        assert_eq!(trace([10, 10, 10, 10, -1]).report().score, Some(20));
        assert_eq!(trace([900, 850, 750]).report().score, Some(0));
    }
}
