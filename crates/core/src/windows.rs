use crate::Sample;
use std::{io, mem::size_of, net::Ipv4Addr, ptr, time::Duration};
use windows_sys::Win32::{
    Foundation::{HANDLE, INVALID_HANDLE_VALUE},
    NetworkManagement::IpHelper::{
        IcmpCloseHandle, IcmpCreateFile, IcmpSendEcho, ICMP_ECHO_REPLY, IP_DEST_HOST_UNREACHABLE,
        IP_DEST_NET_UNREACHABLE, IP_OPTION_INFORMATION, IP_REQ_TIMED_OUT, IP_SUCCESS,
        IP_TTL_EXPIRED_TRANSIT,
    },
};

/// Uses Windows IP Helper directly so the UI language never affects parsing.
pub struct IcmpProbe {
    handle: HANDLE,
    address: u32,
}

// Keep the native header aligned, with space for the echoed data and ICMP errors.
#[repr(C)]
struct Response {
    header: ICMP_ECHO_REPLY,
    extra: [u8; 64],
}

impl IcmpProbe {
    pub fn new(target: Ipv4Addr) -> io::Result<Self> {
        // SAFETY: no arguments. We check the failure sentinel and own the handle.
        let handle = unsafe { IcmpCreateFile() };
        if handle == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        Ok(Self {
            handle,
            address: u32::from_ne_bytes(target.octets()),
        })
    }

    pub fn measure(&mut self, sequence: u32, timeout: Duration) -> io::Result<Sample> {
        match self.echo(sequence, timeout, None)? {
            None => Ok(Sample::Timeout),
            Some(reply) if reply.Status == IP_SUCCESS && reply.Address == self.address => Ok(
                Sample::Reply(Duration::from_millis(reply.RoundTripTime as u64)),
            ),
            Some(reply) => Err(match reply.Status {
                IP_SUCCESS => io::Error::other("unexpected ICMP reply address"),
                IP_DEST_HOST_UNREACHABLE => io::Error::other("destination host unreachable"),
                IP_DEST_NET_UNREACHABLE => io::Error::other("destination network unreachable"),
                status => io::Error::other(format!("Windows ICMP status {status}")),
            }),
        }
    }
    pub(crate) fn hop(
        &mut self,
        ttl: u8,
        timeout: Duration,
    ) -> io::Result<Option<crate::route::Reply>> {
        use crate::route::{Outcome, Reply};
        let opts = IP_OPTION_INFORMATION {
            Ttl: ttl,
            ..Default::default()
        };
        let Some(reply) = self.echo(ttl.into(), timeout, Some(&opts))? else {
            return Ok(None);
        };
        let outcome = match reply.Status {
            IP_SUCCESS if reply.Address == self.address => Outcome::Reached,
            IP_TTL_EXPIRED_TRANSIT => Outcome::Transit,
            IP_DEST_HOST_UNREACHABLE | IP_DEST_NET_UNREACHABLE => Outcome::Unreachable,
            status => return Err(io::Error::other(format!("Windows ICMP status {status}"))),
        };
        Ok(Some(Reply {
            address: Ipv4Addr::from(reply.Address.to_ne_bytes()),
            elapsed: Duration::from_millis(reply.RoundTripTime.into()),
            outcome,
        }))
    }
    fn echo(
        &mut self,
        sequence: u32,
        timeout: Duration,
        opts: Option<&IP_OPTION_INFORMATION>,
    ) -> io::Result<Option<ICMP_ECHO_REPLY>> {
        let mut payload = *b"GMRT0000";
        payload[4..].copy_from_slice(&sequence.to_be_bytes());
        let mut response = Response {
            header: ICMP_ECHO_REPLY::default(),
            extra: [0; 64],
        };
        // SAFETY: synchronous call with an open handle, a live immutable payload,
        // optional live IP options and an exclusive, aligned reply buffer of the given size.
        let count = unsafe {
            IcmpSendEcho(
                self.handle,
                self.address,
                payload.as_ptr().cast(),
                payload.len() as u16,
                opts.map_or(ptr::null(), ptr::from_ref),
                ptr::addr_of_mut!(response).cast(),
                size_of::<Response>() as u32,
                timeout.as_millis().clamp(1, u32::MAX as u128 - 1) as u32,
            )
        };
        if count == 0 {
            let error = io::Error::last_os_error();
            return match error.raw_os_error() {
                Some(code) if code as u32 == IP_REQ_TIMED_OUT => Ok(None),
                _ => Err(error),
            };
        }
        Ok((response.header.Status != IP_REQ_TIMED_OUT).then_some(response.header))
    }
}

impl Drop for IcmpProbe {
    fn drop(&mut self) {
        // SAFETY: the handle was opened successfully, is private and closed once.
        unsafe {
            IcmpCloseHandle(self.handle);
        }
    }
}
