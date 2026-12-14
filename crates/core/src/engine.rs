use crate::{Observation, Sample};
use std::{
    io,
    sync::{mpsc, Condvar, Mutex},
    thread,
    time::{Duration, Instant},
};

/// Shared cancellation wakes every worker waiting for its next scheduled probe.
#[derive(Default)]
pub struct Stop {
    cancelled: Mutex<bool>,
    wake: Condvar,
}

impl Stop {
    pub fn cancel(&self) {
        *self.cancelled.lock().unwrap() = true;
        self.wake.notify_all();
    }

    pub fn requested(&self) -> bool {
        *self.cancelled.lock().unwrap()
    }

    pub(crate) fn wait(&self, duration: Duration) {
        let guard = self.cancelled.lock().unwrap();
        let _wait = self
            .wake
            .wait_timeout_while(guard, duration, |stopped| !*stopped)
            .unwrap();
    }
}

#[derive(Debug)]
pub enum Event {
    Measured(Observation),
    Failed(io::Error),
}

/// Give each target an independent schedule. The probe is opened, used and
/// dropped on the same thread, including for non-Send Windows handles.
/// The callback is serialized on the caller's thread.
pub fn measure_all<T: Sync, M: FnMut(u32) -> io::Result<Sample>>(
    targets: &[T],
    count: u32,
    interval: Duration,
    stop: &Stop,
    open: impl Fn(&T) -> io::Result<M> + Sync,
    mut consume: impl FnMut(usize, Event) -> io::Result<()>,
) -> io::Result<()> {
    let start = Instant::now();
    thread::scope(|scope| {
        let (tx, rx) = mpsc::sync_channel(targets.len() * 2);
        for (index, target) in targets.iter().enumerate() {
            let tx = tx.clone();
            let open = &open;
            scope.spawn(move || {
                let work = || -> io::Result<()> {
                    let mut probe = open(target)?;
                    for seq in 1..=count {
                        if stop.requested() {
                            break;
                        }
                        let began = Instant::now();
                        let sample = probe(seq)?;
                        let event = Event::Measured(Observation {
                            elapsed_ms: start.elapsed().as_millis() as u64,
                            sample,
                        });
                        if tx.send((index, event)).is_err() {
                            break;
                        }
                        if seq < count {
                            stop.wait(interval.saturating_sub(began.elapsed()));
                        }
                    }
                    Ok(())
                };
                if let Err(e) = work() {
                    let _ = tx.send((index, Event::Failed(e)));
                }
            });
        }
        drop(tx);
        for (index, event) in rx {
            if let Err(err) = consume(index, event) {
                stop.cancel();
                return Err(err);
            }
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    #[test]
    fn slow_worker_does_not_block_other_destinations() {
        // First target can complete only after the second target has reported.
        let (tx, rx) = channel();
        let rx = Mutex::new(rx);
        let mut order = Vec::new();
        measure_all(
            &[0, 1],
            1,
            Duration::ZERO,
            &Stop::default(),
            |&n| {
                let rx = &rx;
                Ok(move |_| {
                    if n == 0 {
                        rx.lock()
                            .unwrap()
                            .recv_timeout(Duration::from_secs(3))
                            .unwrap();
                    }
                    Ok(Sample::Timeout)
                })
            },
            |i, _| {
                order.push(i);
                if i == 1 {
                    tx.send(()).unwrap();
                }
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(order, [1, 0]);
    }

    #[test]
    fn probe_failure_does_not_become_loss_or_stop_its_neighbor() {
        let mut counts = [0; 2];
        let mut failed = Vec::new();
        measure_all(
            &[0, 1],
            3,
            Duration::ZERO,
            &Stop::default(),
            |&id| {
                Ok(move |seq| {
                    if id == 0 && seq == 2 {
                        Err(io::Error::other("offline"))
                    } else {
                        Ok(Sample::Timeout)
                    }
                })
            },
            |i, event| {
                match event {
                    Event::Measured(_) => counts[i] += 1,
                    Event::Failed(_) => failed.push(i),
                }
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(counts, [1, 3]);
        assert_eq!(failed, [0]);
    }

    #[test]
    fn stop_wakes_waiters_and_keeps_in_flight_results() {
        let stop = Stop::default();
        let mut finished = 0;
        measure_all(
            &[0, 1],
            10,
            Duration::from_secs(5),
            &stop,
            |_| Ok(|_| Ok(Sample::Timeout)),
            |_, _| {
                finished += 1;
                if finished == 2 {
                    stop.cancel();
                }
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(finished, 2);
    }

    #[test]
    fn failed_output_cancels_workers() {
        let stop = Stop::default();
        let err = measure_all(
            &[0, 1],
            100,
            Duration::ZERO,
            &stop,
            |_| Ok(|_| Ok(Sample::Timeout)),
            |_, _| Err(io::Error::other("output closed")),
        )
        .unwrap_err();
        assert_eq!(err.to_string(), "output closed");
        assert!(stop.requested());
    }
}
