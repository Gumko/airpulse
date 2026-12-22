use crate::model::{NetProbeSnapshot, now_epoch_secs};
use std::ffi::c_void;
use std::mem::size_of;
use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::NetworkManagement::IpHelper::{
    ICMP_ECHO_REPLY, IP_OPTION_INFORMATION, IP_SUCCESS, IcmpCloseHandle, IcmpCreateFile,
    IcmpSendEcho,
};
use windows::Win32::System::Registry::{
    HKEY, HKEY_LOCAL_MACHINE, KEY_READ, REG_SZ, REG_VALUE_TYPE, RegCloseKey, RegOpenKeyExW,
    RegQueryValueExW,
};
use windows::core::{PCWSTR, w};

const IP_FLAG_DF: u8 = 0x02;

/// Reads configured or DHCP IPv4 DNS server for the active Wi-Fi interface GUID.
pub fn discover_system_dns(adapter_guid: &str) -> Option<Ipv4Addr> {
    if adapter_guid.is_empty() {
        return None;
    }
    let path = format!(
        "SYSTEM\\CurrentControlSet\\Services\\Tcpip\\Parameters\\Interfaces\\{}",
        adapter_guid
    );
    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();

    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(wide.as_ptr()),
            0,
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return None;
        }

        let static_dns = read_reg_sz(hkey, w!("NameServer")).and_then(|s| parse_first_ipv4(&s));
        let dhcp_dns = read_reg_sz(hkey, w!("DhcpNameServer")).and_then(|s| parse_first_ipv4(&s));
        let _ = RegCloseKey(hkey);

        static_dns.or(dhcp_dns)
    }
}

fn parse_first_ipv4(raw: &str) -> Option<Ipv4Addr> {
    raw.split(|c: char| c == ',' || c == ' ' || c == ';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .find_map(|tok| tok.parse::<Ipv4Addr>().ok())
}

unsafe fn read_reg_sz(hkey: HKEY, name: PCWSTR) -> Option<String> {
    let mut ty = REG_VALUE_TYPE::default();
    let mut size = 0u32;
    if unsafe { RegQueryValueExW(hkey, name, None, Some(&mut ty), None, Some(&mut size)) }.is_err()
        || size == 0
        || ty != REG_SZ
    {
        return None;
    }
    let mut buf = vec![0u16; (size as usize / 2) + 1];
    if unsafe {
        RegQueryValueExW(
            hkey,
            name,
            None,
            Some(&mut ty),
            Some(buf.as_mut_ptr() as *mut u8),
            Some(&mut size),
        )
    }
    .is_err()
    {
        return None;
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..end]))
}

/// Builds a standard RFC 1035 UDP DNS query packet for `domain` (Type A, Class IN).
pub fn build_dns_query(txid: u16, domain: &str) -> Vec<u8> {
    let mut pkt = Vec::with_capacity(32 + domain.len());
    pkt.extend_from_slice(&txid.to_be_bytes());
    pkt.extend_from_slice(&0x0100u16.to_be_bytes()); // Standard query, Recursion Desired
    pkt.extend_from_slice(&1u16.to_be_bytes()); // QDCOUNT = 1
    pkt.extend_from_slice(&0u16.to_be_bytes()); // ANCOUNT = 0
    pkt.extend_from_slice(&0u16.to_be_bytes()); // NSCOUNT = 0
    pkt.extend_from_slice(&0u16.to_be_bytes()); // ARCOUNT = 0

    for label in domain.split('.').filter(|l| !l.is_empty()) {
        let bytes = label.as_bytes();
        let len = bytes.len().min(63) as u8;
        pkt.push(len);
        pkt.extend_from_slice(&bytes[..len as usize]);
    }
    pkt.push(0); // Root label terminator
    pkt.extend_from_slice(&1u16.to_be_bytes()); // QTYPE = A
    pkt.extend_from_slice(&1u16.to_be_bytes()); // QCLASS = IN
    pkt
}

/// Single on-demand UDP DNS resolution RTT test (zero background polling).
pub fn probe_dns_udp(server: Ipv4Addr, timeout_ms: u64) -> Option<f32> {
    let sock = UdpSocket::bind(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    let _ = sock.set_read_timeout(Some(Duration::from_millis(timeout_ms)));
    let _ = sock.set_write_timeout(Some(Duration::from_millis(timeout_ms)));
    sock.connect(SocketAddrV4::new(server, 53)).ok()?;

    let txid = (now_epoch_secs() as u16) ^ 0xA519;
    let query = build_dns_query(txid, "one.one.one.one");

    let start = Instant::now();
    sock.send(&query).ok()?;
    let mut resp = [0u8; 512];
    let n = sock.recv(&mut resp).ok()?;
    let elapsed_ms = (start.elapsed().as_secs_f64() * 1000.0) as f32;

    if n < 12 {
        return None;
    }
    let rx_id = u16::from_be_bytes([resp[0], resp[1]]);
    let rcode = resp[3] & 0x0F;
    if rx_id == txid && rcode == 0 {
        Some(elapsed_ms.max(0.2))
    } else {
        None
    }
}

fn icmp_df_fits(handle: HANDLE, addr_net: u32, payload_len: usize, timeout_ms: u32) -> bool {
    let payload = vec![0x41u8; payload_len];
    let mut reply_buf = vec![0u8; size_of::<ICMP_ECHO_REPLY>() + payload_len + 64];
    let opts = IP_OPTION_INFORMATION {
        Ttl: 64,
        Flags: IP_FLAG_DF,
        ..Default::default()
    };

    let count = unsafe {
        IcmpSendEcho(
            handle,
            addr_net,
            payload.as_ptr() as *const c_void,
            payload_len as u16,
            Some(&opts),
            reply_buf.as_mut_ptr() as *mut c_void,
            reply_buf.len() as u32,
            timeout_ms,
        )
    };
    if count == 0 {
        return false;
    }
    let reply = unsafe { &*(reply_buf.as_ptr() as *const ICMP_ECHO_REPLY) };
    reply.Status == IP_SUCCESS
}

/// Discovers largest unfragmented IPv4 Path MTU (1280..=1500) using DF-flagged ICMP binary search.
pub fn probe_path_mtu(target: Ipv4Addr, timeout_ms: u32) -> Option<u16> {
    let handle: HANDLE = unsafe { IcmpCreateFile() }.ok()?;
    let addr_net = u32::from_ne_bytes(target.octets());

    // Fast path: 1472 payload + 28 IP/ICMP headers = 1500 bytes
    if icmp_df_fits(handle, addr_net, 1472, timeout_ms) {
        unsafe {
            let _ = IcmpCloseHandle(handle);
        }
        return Some(1500);
    }

    // Binary search between 1252 (MTU 1280) and 1471 (MTU 1499)
    let mut lo: usize = 1252;
    let mut hi: usize = 1471;
    let mut best: Option<usize> = None;

    if icmp_df_fits(handle, addr_net, lo, timeout_ms) {
        best = Some(lo);
        while lo <= hi {
            let mid = lo + (hi - lo) / 2;
            if icmp_df_fits(handle, addr_net, mid, timeout_ms) {
                best = Some(mid);
                lo = mid + 1;
            } else {
                hi = mid - 1;
            }
        }
    }

    unsafe {
        let _ = IcmpCloseHandle(handle);
    }
    best.map(|p| (p + 28) as u16)
}

/// Executes on-demand DNS benchmark (System DNS vs 1.1.1.1 vs 8.8.8.8) and Path MTU test in parallel.
pub fn run_on_demand_probe(adapter_guid: &str, wan_target: Ipv4Addr) -> NetProbeSnapshot {
    let sys_dns = discover_system_dns(adapter_guid);

    let (sys_ms, cf_ms, gg_ms, mtu) = std::thread::scope(|s| {
        let sys_job = s.spawn(move || sys_dns.and_then(|ip| probe_dns_udp(ip, 1000)));
        let cf_job = s.spawn(|| probe_dns_udp(Ipv4Addr::new(1, 1, 1, 1), 1000));
        let gg_job = s.spawn(|| probe_dns_udp(Ipv4Addr::new(8, 8, 8, 8), 1000));
        let mtu_job = s.spawn(move || probe_path_mtu(wan_target, 750));

        (
            sys_job.join().unwrap_or(None),
            cf_job.join().unwrap_or(None),
            gg_job.join().unwrap_or(None),
            mtu_job.join().unwrap_or(None),
        )
    });

    NetProbeSnapshot {
        running: false,
        completed_epoch: now_epoch_secs(),
        system_dns_ip: sys_dns.map(|ip| ip.to_string()).unwrap_or_default(),
        system_dns_ms: sys_ms,
        cloudflare_dns_ms: cf_ms,
        google_dns_ms: gg_ms,
        path_mtu: mtu,
        mtu_target: wan_target.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_dns_query_packet() {
        let pkt = build_dns_query(0x1234, "one.one.one.one");
        assert_eq!(pkt[0], 0x12);
        assert_eq!(pkt[1], 0x34);
        assert_eq!(pkt[4], 0x00);
        assert_eq!(pkt[5], 0x01); // 1 question
        assert_eq!(pkt[12], 3); // "one" length
        assert_eq!(&pkt[13..16], b"one");
        // Ends with root 0x00, QTYPE A (0,1), QCLASS IN (0,1)
        let tail = &pkt[pkt.len() - 5..];
        assert_eq!(tail, &[0, 0, 1, 0, 1]);
    }

    #[test]
    fn test_parse_first_ipv4() {
        assert_eq!(
            parse_first_ipv4("192.168.1.1,1.1.1.1"),
            Some(Ipv4Addr::new(192, 168, 1, 1))
        );
        assert_eq!(
            parse_first_ipv4("  192.168.1.1 "),
            Some(Ipv4Addr::new(192, 168, 1, 1))
        );
        assert_eq!(parse_first_ipv4(""), None);
    }
}
