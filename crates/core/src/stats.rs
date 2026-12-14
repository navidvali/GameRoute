use crate::Sample;
use std::time::Duration;

/// Constant-space statistics over the current run, with all times in milliseconds.
#[derive(Default, Debug)]
pub struct Stats {
    sent: u64,
    received: u64,
    min: f64,
    max: f64,
    mean: f64,
    previous: Option<f64>,
    pairs: u64,
    jitter: f64,
}

impl Stats {
    pub fn record(&mut self, sample: Sample) {
        self.sent += 1;
        let Sample::Reply(rtt) = sample else {
            // A gap breaks the pair. Never substitute a zero RTT for a timeout.
            self.previous = None;
            return;
        };
        let ms = milliseconds(rtt);
        self.received += 1;
        self.min = if self.received == 1 {
            ms
        } else {
            self.min.min(ms)
        };
        self.max = self.max.max(ms);
        self.mean += (ms - self.mean) / self.received as f64;
        if let Some(last) = self.previous.replace(ms) {
            self.pairs += 1;
            self.jitter += ((ms - last).abs() - self.jitter) / self.pairs as f64;
        }
    }

    pub fn sent(&self) -> u64 {
        self.sent
    }
    pub fn received(&self) -> u64 {
        self.received
    }
    pub fn lost(&self) -> u64 {
        self.sent - self.received
    }

    pub fn loss_percent(&self) -> Option<f64> {
        (self.sent > 0).then(|| 100.0 * self.lost() as f64 / self.sent as f64)
    }

    /// Minimum, arithmetic mean and maximum RTT of successful probes.
    pub fn rtt_ms(&self) -> Option<(f64, f64, f64)> {
        (self.received > 0).then_some((self.min, self.mean, self.max))
    }

    /// Mean absolute RTT change between adjacent successful probes.
    pub fn jitter_ms(&self) -> Option<f64> {
        (self.pairs > 0).then_some(self.jitter)
    }
}

fn milliseconds(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use Sample::{Reply, Timeout};

    fn stats(samples: &[Sample]) -> Stats {
        let mut stats = Stats::default();
        for &sample in samples {
            stats.record(sample);
        }
        stats
    }

    fn ms(n: u64) -> Sample {
        Reply(Duration::from_millis(n))
    }

    #[test]
    fn empty_run_has_no_estimates() {
        let s = stats(&[]);
        assert_eq!(s.loss_percent(), None);
        assert_eq!(s.rtt_ms(), None);
        assert_eq!(s.jitter_ms(), None);
    }

    #[test]
    fn one_submillisecond_reply_preserves_precision() {
        let s = stats(&[Reply(Duration::from_micros(250))]);
        assert_eq!(s.rtt_ms(), Some((0.25, 0.25, 0.25)));
        assert_eq!(s.jitter_ms(), None);
        assert_eq!(s.loss_percent(), Some(0.0));
    }

    #[test]
    fn consecutive_rtts_use_absolute_differences() {
        let s = stats(&[ms(10), ms(22), ms(16)]);
        assert_eq!(s.rtt_ms(), Some((10.0, 16.0, 22.0)));
        assert_eq!(s.jitter_ms(), Some(9.0));
    }

    #[test]
    fn real_zero_is_different_from_missing_data() {
        let s = stats(&[ms(0), ms(0)]);
        assert_eq!(s.rtt_ms(), Some((0.0, 0.0, 0.0)));
        assert_eq!(s.jitter_ms(), Some(0.0));
    }

    #[test]
    fn gaps_break_pairs_but_retain_history() {
        let s = stats(&[ms(8), ms(12), Timeout, ms(90), ms(100)]);
        assert_eq!((s.sent(), s.received(), s.lost()), (5, 4, 1));
        assert_eq!(s.rtt_ms(), Some((8.0, 52.5, 100.0)));
        assert_eq!(s.jitter_ms(), Some(7.0));
        assert_eq!(s.loss_percent(), Some(20.0));
        assert_eq!(stats(&[ms(1), Timeout, ms(2)]).jitter_ms(), None);
    }

    #[test]
    fn all_timeouts_have_loss_but_no_latency_or_jitter() {
        let s = stats(&[Timeout, Timeout]);
        assert_eq!(s.loss_percent(), Some(100.0));
        assert_eq!(s.rtt_ms(), None);
        assert_eq!(s.jitter_ms(), None);
    }
}
