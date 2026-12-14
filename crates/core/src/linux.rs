use crate::Sample;
use socket2::{Domain, Protocol, Socket, Type};
use std::{
    io::{self, ErrorKind, Read},
    net::{Ipv4Addr, SocketAddrV4},
    time::{Duration, Instant},
};

/// A connected Linux ping socket. The kernel sets the identifier and checksum,
/// filters on the identifier and peer, and strips the IPv4 header.
pub struct IcmpProbe(Socket);

impl IcmpProbe {
    pub fn new(target: Ipv4Addr) -> io::Result<Self> {
        let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::ICMPV4))
            .map_err(|e| match e.kind() {
                ErrorKind::PermissionDenied => io::Error::new(e.kind(),
                    format!("ICMP ping sockets are disabled for this user ({e}). Check net.ipv4.ping_group_range or try 'gameroute demo'.")),
                _ => e,
            })?;
        socket.connect(&SocketAddrV4::new(target, 0).into())?;
        Ok(Self(socket))
    }

    pub fn measure(&mut self, sequence: u32, timeout: Duration) -> io::Result<Sample> {
        let request = echo_request(sequence);
        let start = Instant::now();
        self.0.send(&request)?;
        let mut buf = [0; 128];
        loop {
            let remaining = timeout.saturating_sub(start.elapsed());
            if remaining.is_zero() {
                return Ok(Sample::Timeout);
            }
            self.0.set_read_timeout(Some(remaining))?;
            match self.0.read(&mut buf) {
                Ok(n) => {
                    let elapsed = start.elapsed();
                    if elapsed > timeout {
                        return Ok(Sample::Timeout);
                    }
                    if matches_reply(&buf[..n], &request) {
                        return Ok(Sample::Reply(elapsed));
                    }
                }
                Err(e)
                    if matches!(
                        e.kind(),
                        ErrorKind::Interrupted | ErrorKind::WouldBlock | ErrorKind::TimedOut
                    ) =>
                {
                    continue
                }
                Err(e) => return Err(e),
            }
        }
    }
}

fn echo_request(sequence: u32) -> [u8; 16] {
    let mut packet = [0; 16];
    packet[0] = 8; // ICMPv4 Echo Request
    packet[6..8].copy_from_slice(&(sequence as u16).to_be_bytes());
    packet[8..12].copy_from_slice(b"GMRT");
    // Keep the full sequence in the payload across 16-bit header wraparound.
    packet[12..].copy_from_slice(&sequence.to_be_bytes());
    packet
}

fn matches_reply(packet: &[u8], request: &[u8; 16]) -> bool {
    packet.len() == request.len() && packet[..2] == [0, 0] && packet[6..] == request[6..]
}

/// Each probe owns one connected UDP socket. The error queue identifies the
/// responding router even when the original packet carries no quoted payload.
pub(crate) fn hop(
    target: Ipv4Addr,
    ttl: u8,
    timeout: Duration,
) -> io::Result<Option<crate::route::Reply>> {
    use std::{mem::size_of_val, net::UdpSocket, os::fd::AsRawFd};
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
    socket.connect((target, 33434))?;
    socket.set_ttl(ttl.into())?;
    let fd = socket.as_raw_fd();
    let on: libc::c_int = 1;
    // SAFETY: fd lives for the entire call. The option points to a valid c_int.
    if unsafe {
        libc::setsockopt(
            fd,
            libc::IPPROTO_IP,
            libc::IP_RECVERR,
            (&on as *const libc::c_int).cast(),
            size_of_val(&on) as libc::socklen_t,
        )
    } < 0
    {
        return Err(io::Error::last_os_error());
    }
    let began = Instant::now();
    socket.send(b"GameRoute")?;
    let mut event = libc::pollfd {
        fd,
        events: libc::POLLERR,
        revents: 0,
    };
    loop {
        let left = timeout.saturating_sub(began.elapsed());
        if left.is_zero() {
            return Ok(None);
        }
        // SAFETY: one valid pollfd. The timeout is bounded by route::TIMEOUT.
        let n = unsafe { libc::poll(&mut event, 1, left.as_millis().max(1) as i32) };
        if n < 0 {
            let err = io::Error::last_os_error();
            if err.kind() == ErrorKind::Interrupted {
                continue;
            }
            return Err(err);
        }
        if n == 0 {
            return Ok(None);
        }
        let elapsed = began.elapsed();
        if event.revents & libc::POLLERR == 0 {
            return Err(io::Error::other("route socket closed"));
        }
        return read_hop_error(fd, target, elapsed);
    }
}

fn read_hop_error(
    fd: libc::c_int,
    target: Ipv4Addr,
    elapsed: Duration,
) -> io::Result<Option<crate::route::Reply>> {
    use crate::route::{Outcome, Reply};
    use std::mem::{size_of, size_of_val};
    let mut control = [0usize; 64];
    // SAFETY: an empty msghdr has null pointers and zero lengths. Only the
    // aligned ancillary buffer is requested, and remains live through parsing.
    let mut msg: libc::msghdr = unsafe { std::mem::zeroed() };
    msg.msg_control = control.as_mut_ptr().cast();
    msg.msg_controllen = size_of_val(&control) as _;
    // SAFETY: msg describes the exclusively borrowed buffer above.
    if unsafe { libc::recvmsg(fd, &mut msg, libc::MSG_ERRQUEUE | libc::MSG_DONTWAIT) } < 0 {
        return Err(io::Error::last_os_error());
    }
    let malformed = || io::Error::other("Incomplete route response from kernel");
    if msg.msg_flags & libc::MSG_CTRUNC != 0 {
        return Err(malformed());
    }
    // SAFETY: the kernel supplies a native cmsghdr. IP_RECVERR is the only
    // ancillary option enabled. Check both lengths before reading the error
    // and the immediately following IPv4 source address.
    let (err, addr) = unsafe {
        let header = libc::CMSG_FIRSTHDR(&msg);
        let needed = libc::CMSG_LEN(
            (size_of::<libc::sock_extended_err>() + size_of::<libc::sockaddr_in>()) as u32,
        ) as usize;
        if header.is_null()
            || (msg.msg_controllen as usize) < needed
            || ((*header).cmsg_len as usize) < needed
            || (*header).cmsg_level != libc::IPPROTO_IP
            || (*header).cmsg_type != libc::IP_RECVERR
        {
            return Err(malformed());
        }
        let info = libc::CMSG_DATA(header).cast::<libc::sock_extended_err>();
        (
            info.read_unaligned(),
            libc::SO_EE_OFFENDER(info)
                .cast::<libc::sockaddr_in>()
                .read_unaligned(),
        )
    };
    if err.ee_origin != libc::SO_EE_ORIGIN_ICMP {
        return Err(io::Error::from_raw_os_error(err.ee_errno as i32));
    }
    if addr.sin_family as i32 != libc::AF_INET {
        return Err(malformed());
    }
    let address = Ipv4Addr::from(addr.sin_addr.s_addr.to_ne_bytes());
    let outcome = match (err.ee_type, err.ee_code) {
        (11, 0) => Outcome::Transit,
        (3, 3) if address == target => Outcome::Reached,
        (3, _) => Outcome::Unreachable,
        _ => return Err(io::Error::other("Unexpected ICMP response during trace")),
    };
    Ok(Some(Reply {
        address,
        elapsed,
        outcome,
    }))
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::{net::UdpSocket, thread};

    fn reply(seq: u32) -> [u8; 16] {
        let mut p = echo_request(seq);
        p[0] = 0;
        p[2..6].copy_from_slice(&[1, 2, 3, 4]);
        p
    }

    #[test]
    fn validates_type_code_length_sequence_and_payload() {
        let req = echo_request(1);
        assert!(matches_reply(&reply(1), &req));
        assert!(!matches_reply(&req, &req));
        assert!(!matches_reply(&[], &req));
        assert!(!matches_reply(&reply(1)[..15], &req));
        assert!(!matches_reply(&reply(65537), &req));
        for i in [1, 6, 9, 14] {
            let mut bad = reply(1);
            bad[i] ^= 1;
            assert!(!matches_reply(&bad, &req));
        }
    }

    // Exercise the real send/receive loop with datagrams even on restricted CI.
    fn pair() -> (IcmpProbe, UdpSocket) {
        let local = (Ipv4Addr::LOCALHOST, 0);
        let a = UdpSocket::bind(local).unwrap();
        let b = UdpSocket::bind(local).unwrap();
        a.connect(b.local_addr().unwrap()).unwrap();
        b.connect(a.local_addr().unwrap()).unwrap();
        b.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        (IcmpProbe(a.into()), b)
    }

    #[test]
    fn ignores_late_packets_until_matching_reply() {
        let (mut probe, peer) = pair();
        let worker = thread::spawn(move || {
            let mut buf = [0; 32];
            let n = peer.recv(&mut buf).unwrap();
            assert_eq!(&buf[..n], &echo_request(2));
            peer.send(&reply(1)).unwrap();
            peer.send(&reply(2)).unwrap();
        });
        let sample = probe.measure(2, Duration::from_secs(2)).unwrap();
        worker.join().unwrap();
        assert!(matches!(sample, Sample::Reply(_)));
    }

    #[test]
    fn missing_reply_times_out() {
        let (mut probe, _peer) = pair();
        assert_eq!(
            probe.measure(1, Duration::from_millis(20)).unwrap(),
            Sample::Timeout
        );
    }
}
