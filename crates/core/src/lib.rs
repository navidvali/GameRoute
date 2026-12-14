//! Independent ICMP measurements, with one outstanding probe per destination.

mod report;
pub mod route;
pub use report::{Observation, Report, Trace};
mod engine;
pub use engine::{measure_all, Event, Stop};

mod stats;
pub use stats::Stats;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::IcmpProbe;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::IcmpProbe;
#[cfg(not(any(windows, target_os = "linux")))]
compile_error!("GameRoute currently supports Windows and Linux.");

/// A completed probe. System errors are returned separately and never counted as loss.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sample {
    Reply(std::time::Duration),
    Timeout,
}

pub mod demo;
use std::{
    io::{self, ErrorKind},
    net::{IpAddr, Ipv4Addr, ToSocketAddrs},
};

/// Resolve a single IPv4 destination once, before any timed probes.
pub fn resolve(host: &str) -> io::Result<Ipv4Addr> {
    let invalid = |msg| io::Error::new(ErrorKind::InvalidInput, msg);
    let bare = host.strip_suffix('.').unwrap_or(host);
    if bare.is_empty()
        || bare.len() > 253
        || !bare.is_ascii()
        || bare.split('.').any(|label| {
            label.is_empty()
                || label.len() > 63
                || label.starts_with('-')
                || label.ends_with('-')
                || !label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
    {
        return Err(invalid(
            "enter an ASCII hostname or IPv4 address without a URL, port or spaces",
        ));
    }
    if bare.bytes().all(|b| b.is_ascii_digit() || b == b'.') && host.parse::<Ipv4Addr>().is_err() {
        return Err(invalid(
            "use four decimal IPv4 octets from 0 to 255, for example 127.0.0.1",
        ));
    }
    let ip = (host, 0)
        .to_socket_addrs()
        .map_err(|e| io::Error::new(e.kind(), format!("could not resolve {host}: {e}")))?
        .find_map(|addr| match addr.ip() {
            IpAddr::V4(ip) => Some(ip),
            _ => None,
        })
        .ok_or_else(|| invalid("this host has no IPv4 address"))?;
    if ip.is_multicast() || ip.is_broadcast() || ip.is_unspecified() {
        return Err(invalid("choose a single unicast IPv4 destination"));
    }
    Ok(ip)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn malformed_hosts_fail_before_dns() {
        for h in [
            "127.1",
            "123",
            "256.0.0.1",
            "192.168.1.010",
            "foo..bar",
            "-wrong",
            "bad\nname",
            "example.com/path",
            "192.168.1.1:80",
            "a@b",
            &"a".repeat(64),
        ] {
            assert_eq!(
                resolve(h).unwrap_err().kind(),
                ErrorKind::InvalidInput,
                "{h:?}"
            );
        }
    }
}
