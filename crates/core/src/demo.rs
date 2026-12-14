//! A repeatable, local exercise for the live display. Neither socket is public.
use crate::Sample;
use std::{
    io,
    net::{Ipv4Addr, UdpSocket},
    thread,
    time::{Duration, Instant},
};

pub const COUNT: u32 = 8;
pub const INTERVAL: Duration = Duration::from_millis(250);
pub const TIMEOUT: Duration = Duration::from_millis(200);

pub struct Demo {
    steady: bool,
    client: UdpSocket,
    peer: UdpSocket,
}

impl Demo {
    pub fn new(steady: bool) -> io::Result<Self> {
        let local = (Ipv4Addr::LOCALHOST, 0);
        let client = UdpSocket::bind(local)?;
        let peer = UdpSocket::bind(local)?;
        client.connect(peer.local_addr()?)?;
        peer.connect(client.local_addr()?)?;
        client.set_read_timeout(Some(TIMEOUT))?;
        peer.set_read_timeout(Some(TIMEOUT))?;
        Ok(Self {
            client,
            peer,
            steady,
        })
    }

    pub fn measure(&self, seq: u32) -> io::Result<Sample> {
        let delay = match (self.steady, seq) {
            (true, _) => Some(25),
            (false, 4) => Some(85),
            (false, 5) => None,
            _ => Some(15),
        };
        self.echo(seq, delay)
    }

    /// Send a loopback packet, optionally delaying or suppressing its echo.
    pub fn echo(&self, seq: u32, delay_ms: Option<u64>) -> io::Result<Sample> {
        let mut packet = [0; 4];
        let start = Instant::now();
        self.client.send(&seq.to_be_bytes())?;
        self.peer.recv(&mut packet)?;
        if let Some(ms) = delay_ms {
            thread::sleep(Duration::from_millis(ms));
            self.peer.send(&packet)?;
        }
        match self.client.recv(&mut packet) {
            Ok(4) if u32::from_be_bytes(packet) == seq => Ok(Sample::Reply(start.elapsed())),
            Ok(_) => Err(io::Error::other("unexpected demo packet")),
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
                ) =>
            {
                Ok(Sample::Timeout)
            }
            Err(e) => Err(e),
        }
    }
}
