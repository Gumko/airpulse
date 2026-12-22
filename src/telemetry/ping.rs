use std::ffi::c_void;
use std::mem::size_of;
use std::net::Ipv4Addr;
use std::time::Instant;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::NetworkManagement::IpHelper::{
    ICMP_ECHO_REPLY, IP_OPTION_INFORMATION, IP_SUCCESS, IP_TTL_EXPIRED_TRANSIT, IcmpCloseHandle,
    IcmpCreateFile, IcmpSendEcho,
};

const ICMP_PAYLOAD: &[u8] = b"AirPulsePingProbe012345678901234"; // 32 bytes

/// Native zero-process-spawn ICMP Echo probe using iphlpapi.dll with sub-millisecond timing.
pub fn ping_ipv4(ip: Ipv4Addr, timeout_ms: u32) -> Option<f32> {
    let handle: HANDLE = unsafe { IcmpCreateFile() }.ok()?;
    let addr_net = u32::from_ne_bytes(ip.octets());
    let mut reply_buf = vec![0u8; size_of::<ICMP_ECHO_REPLY>() + ICMP_PAYLOAD.len() + 32];

    let start = Instant::now();
    let count = unsafe {
        IcmpSendEcho(
            handle,
            addr_net,
            ICMP_PAYLOAD.as_ptr() as *const c_void,
            ICMP_PAYLOAD.len() as u16,
            None,
            reply_buf.as_mut_ptr() as *mut c_void,
            reply_buf.len() as u32,
            timeout_ms,
        )
    };
    let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;

    unsafe {
        let _ = IcmpCloseHandle(handle);
    }

    if count == 0 {
        return None;
    }

    let reply = unsafe { &*(reply_buf.as_ptr() as *const ICMP_ECHO_REPLY) };
    if reply.Status != IP_SUCCESS {
        return None;
    }

    let rtt = elapsed_ms as f32;
    let kernel_rtt = reply.RoundTripTime as f32;
    let refined = if kernel_rtt > 0.0 && (rtt - kernel_rtt).abs() > 3.0 {
        kernel_rtt
    } else {
        rtt.max(0.1)
    };
    Some(refined)
}

/// Discovers the first ISP hop beyond the home router using TTL=2 (Mini-MTR).
pub fn discover_isp_hop(
    wan_ip: Ipv4Addr,
    gateway_ip: Option<Ipv4Addr>,
    timeout_ms: u32,
) -> Option<Ipv4Addr> {
    let handle: HANDLE = unsafe { IcmpCreateFile() }.ok()?;
    let addr_net = u32::from_ne_bytes(wan_ip.octets());
    let mut reply_buf = vec![0u8; size_of::<ICMP_ECHO_REPLY>() + ICMP_PAYLOAD.len() + 64];
    let opts = IP_OPTION_INFORMATION {
        Ttl: 2,
        ..Default::default()
    };

    let count = unsafe {
        IcmpSendEcho(
            handle,
            addr_net,
            ICMP_PAYLOAD.as_ptr() as *const c_void,
            ICMP_PAYLOAD.len() as u16,
            Some(&opts),
            reply_buf.as_mut_ptr() as *mut c_void,
            reply_buf.len() as u32,
            timeout_ms,
        )
    };

    unsafe {
        let _ = IcmpCloseHandle(handle);
    }

    if count == 0 {
        return None;
    }

    let reply = unsafe { &*(reply_buf.as_ptr() as *const ICMP_ECHO_REPLY) };
    if reply.Status != IP_TTL_EXPIRED_TRANSIT && reply.Status != IP_SUCCESS {
        return None;
    }

    let hop = Ipv4Addr::from(reply.Address.to_ne_bytes());
    if hop.is_unspecified()
        || hop.is_loopback()
        || Some(hop) == gateway_ip
        || hop == wan_ip
    {
        return None;
    }
    Some(hop)
}

/// Probe Gateway (Wi-Fi), ISP Hop 2 (WAN edge), and Internet Target in parallel.
pub fn ping_triple(
    gateway: Option<Ipv4Addr>,
    isp_hop: Option<Ipv4Addr>,
    wan: Option<Ipv4Addr>,
    timeout_ms: u32,
) -> (Option<f32>, Option<f32>, Option<f32>) {
    std::thread::scope(|s| {
        let gw_job = s.spawn(move || gateway.and_then(|ip| ping_ipv4(ip, timeout_ms)));
        let hop_job = s.spawn(move || isp_hop.and_then(|ip| ping_ipv4(ip, timeout_ms)));
        let wan_job = s.spawn(move || wan.and_then(|ip| ping_ipv4(ip, timeout_ms)));
        let gw_ms = gw_job.join().unwrap_or(None);
        let hop_ms = hop_job.join().unwrap_or(None);
        let wan_ms = wan_job.join().unwrap_or(None);
        (gw_ms, hop_ms, wan_ms)
    })
}
