//! A bounded, on-demand IPv4 path snapshot for one destination.
use crate::Stop;
use std::{io, net::Ipv4Addr, time::Duration};

pub const MAX_HOPS: u8 = 24;
pub const TIMEOUT: Duration = Duration::from_millis(700);
const GAP: Duration = Duration::from_millis(50);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Transit,
    Reached,
    Unreachable,
    Timeout,
}

impl Outcome {
    pub fn label(self) -> &'static str {
        match self {
            Self::Transit => "transit",
            Self::Reached => "reached",
            Self::Unreachable => "unreachable",
            Self::Timeout => "timeout",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Reply {
    pub address: Ipv4Addr,
    pub elapsed: Duration,
    pub outcome: Outcome,
}

#[derive(Debug)]
pub struct Hop {
    pub ttl: u8,
    pub probes: [Option<Reply>; 2],
}

impl Hop {
    pub fn outcome(&self) -> Outcome {
        let mut result = Outcome::Timeout;
        for sample in self.probes.iter().flatten() {
            match sample.outcome {
                Outcome::Reached => return Outcome::Reached,
                Outcome::Unreachable => result = Outcome::Unreachable,
                Outcome::Transit if result == Outcome::Timeout => result = Outcome::Transit,
                _ => {}
            }
        }
        result
    }

    pub fn best(&self) -> Option<Reply> {
        self.probes
            .iter()
            .flatten()
            .filter(|r| r.outcome == self.outcome())
            .min_by_key(|r| r.elapsed)
            .copied()
    }
}

fn walk(
    stop: &Stop,
    mut probe: impl FnMut(u8) -> io::Result<Option<Reply>>,
    mut send: impl FnMut(Hop) -> io::Result<()>,
) -> io::Result<Outcome> {
    for ttl in 1..=MAX_HOPS {
        let mut probes = [None; 2];
        for sample in &mut probes {
            if stop.requested() {
                return Err(io::Error::new(io::ErrorKind::Interrupted, "Trace stopped"));
            }
            *sample = probe(ttl)?;
            stop.wait(GAP);
        }
        let hop = Hop { ttl, probes };
        let state = hop.outcome();
        send(hop)?;
        if matches!(state, Outcome::Reached | Outcome::Unreachable) || ttl == MAX_HOPS {
            return Ok(state);
        }
    }
    unreachable!()
}

pub fn trace(
    ip: Ipv4Addr,
    stop: &Stop,
    send: impl FnMut(Hop) -> io::Result<()>,
) -> io::Result<Outcome> {
    if ip.is_unspecified() || ip.is_multicast() || ip.is_broadcast() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Choose one unicast IPv4 address",
        ));
    }
    #[cfg(windows)]
    let mut probe = crate::IcmpProbe::new(ip)?;
    #[cfg(windows)]
    let measure = |ttl| probe.hop(ttl, TIMEOUT);
    #[cfg(target_os = "linux")]
    let measure = |ttl| crate::linux::hop(ip, ttl, TIMEOUT);
    walk(stop, measure, send)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn reply(outcome: Outcome, ms: u64) -> Option<Reply> {
        Some(Reply {
            address: Ipv4Addr::LOCALHOST,
            outcome,
            elapsed: Duration::from_millis(ms),
        })
    }

    #[test]
    fn timeouts_are_gaps_and_destination_ends_walk() {
        let mut seen = Vec::new();
        let end = walk(
            &Stop::default(),
            |ttl| {
                Ok(match ttl {
                    1 => reply(Outcome::Transit, 8),
                    2 => None,
                    3 => reply(Outcome::Reached, 12),
                    _ => panic!("trace continued past destination"),
                })
            },
            |hop| {
                seen.push(hop);
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(end, Outcome::Reached);
        assert_eq!(seen.len(), 3);
        assert!(seen[1].best().is_none());
        assert_eq!(seen[0].best().unwrap().elapsed.as_millis(), 8);
    }

    #[test]
    fn mixed_replies_keep_destination_and_fastest_matching_sample() {
        let mut h = Hop {
            ttl: 1,
            probes: [reply(Outcome::Transit, 1), reply(Outcome::Reached, 7)],
        };
        assert_eq!(h.best().unwrap().outcome, Outcome::Reached);
        h.probes[0] = reply(Outcome::Reached, 2);
        assert_eq!(h.best().unwrap().elapsed.as_millis(), 2);
    }

    #[test]
    fn cancelled_walk_sends_nothing() {
        let stop = Stop::default();
        stop.cancel();
        let err = walk(&stop, |_| panic!(), |_| panic!()).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::Interrupted);
    }

    #[test]
    fn unreachable_is_terminal_and_transport_failure_is_separate() {
        let s = Stop::default();
        assert_eq!(
            walk(
                &s,
                |_| Ok(reply(Outcome::Unreachable, 1)),
                |h| {
                    assert_eq!(h.ttl, 1);
                    Ok(())
                }
            )
            .unwrap(),
            Outcome::Unreachable
        );
        assert!(walk(&s, |_| Err(io::Error::other("socket")), |_| panic!()).is_err());
    }
}
