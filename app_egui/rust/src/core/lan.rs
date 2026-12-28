use std::collections::BTreeMap;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde::Deserialize;
use socket2::{Domain, Socket, Type};

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WifiInfo {
    pub connected: bool,
    pub ssid: Option<String>,
    pub bssid: Option<String>,
    pub ip: Option<String>,
    pub gateway: Option<String>,
    pub prefix: Option<u32>,
    #[serde(default)]
    pub dns: Vec<String>,
    pub link_mbps: Option<i64>,
    /// This app's traffic goes through a VPN, not straight onto the Wi-Fi.
    #[serde(default)]
    pub vpn: bool,
}

/// The addresses worth trying: the user's own subnet, never more than 254 of
/// them and never anything on the internet.
pub fn addresses_around(ip: &str, prefix: Option<u32>) -> Vec<Ipv4Addr> {
    let Some(ip) = ip.parse::<Ipv4Addr>().ok().filter(Ipv4Addr::is_private) else {
        return Vec::new();
    };
    let size = 1u32 << (32 - prefix.unwrap_or(24).clamp(24, 30));
    let base = u32::from(ip) & !(size - 1);
    (1..size - 1).map(|i| Ipv4Addr::from(base + i)).collect()
}

const PORTS: [(u16, Option<&str>); 5] = [
    (62078, Some("iPhone or iPad")),
    (445, Some("Computer")),
    (8009, Some("TV or speaker")),
    (80, None),
    (443, None),
];
const AT_ONCE: usize = 120;

/// A running or finished scan. Dropping it stops the scan.
pub struct Scan {
    shared: Arc<Shared>,
}

#[derive(Default)]
struct Shared {
    stop: AtomicBool,
    next: AtomicUsize,
    working: AtomicUsize,
    failed: AtomicBool,
    /// Who answered, with the best port index that gave something away.
    found: Mutex<BTreeMap<Ipv4Addr, usize>>,
}

impl Drop for Scan {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
    }
}

impl Scan {
    /// Knocks on a few common ports. A refusal still proves something is there.
    pub fn start(own: &str, prefix: Option<u32>) -> Self {
        let shared = Arc::new(Shared::default());
        let me = own.parse::<Ipv4Addr>().unwrap_or(Ipv4Addr::UNSPECIFIED);
        let tasks: Arc<Vec<(Ipv4Addr, usize)>> = Arc::new(
            addresses_around(own, prefix)
                .into_iter()
                .filter(|a| *a != me)
                .flat_map(|a| (0..PORTS.len()).map(move |p| (a, p)))
                .collect(),
        );
        for _ in 0..AT_ONCE.min(tasks.len()) {
            let (s, tasks) = (shared.clone(), tasks.clone());
            shared.working.fetch_add(1, Ordering::SeqCst);
            let worker = move || {
                while !s.stop.load(Ordering::Relaxed)
                    && let Some(&(ip, port)) = tasks.get(s.next.fetch_add(1, Ordering::Relaxed))
                {
                    match knock(me, ip, PORTS[port].0) {
                        Ok(None) => {}
                        Ok(Some(open)) => {
                            let hint = if open && PORTS[port].1.is_some() { port } else { PORTS.len() };
                            let mut found = s.found.lock().unwrap_or_else(PoisonError::into_inner);
                            found.entry(ip).and_modify(|h| *h = hint.min(*h)).or_insert(hint);
                        }
                        Err(()) => {
                            s.failed.store(true, Ordering::Relaxed);
                            break;
                        }
                    }
                }
                s.working.fetch_sub(1, Ordering::SeqCst);
            };
            if std::thread::Builder::new().stack_size(128 * 1024).spawn(worker).is_err() {
                shared.working.fetch_sub(1, Ordering::SeqCst);
                break;
            }
        }
        Self { shared }
    }

    pub fn running(&self) -> bool {
        self.shared.working.load(Ordering::SeqCst) > 0
    }

    pub fn failed(&self) -> bool {
        self.shared.failed.load(Ordering::Relaxed)
    }

    /// Address and what it seems to be.
    pub fn hosts(&self, gateway: Option<&str>) -> Vec<(String, &'static str)> {
        let found = self.shared.found.lock().unwrap_or_else(PoisonError::into_inner);
        found
            .iter()
            .map(|(ip, hint)| {
                let ip = ip.to_string();
                let what = if gateway == Some(ip.as_str()) {
                    "Router"
                } else {
                    PORTS.get(*hint).and_then(|p| p.1).unwrap_or("Device")
                };
                (ip, what)
            })
            .collect()
    }
}

/// Some(true) if the port is open, Some(false) if it was refused, None for no
/// answer. An error means that this phone's own address is gone.
fn knock(own: Ipv4Addr, ip: Ipv4Addr, port: u16) -> Result<Option<bool>, ()> {
    let socket = Socket::new(Domain::IPV4, Type::STREAM, None).map_err(drop)?;
    // From the Wi-Fi address, so that it cannot go out over mobile data.
    socket.bind(&SocketAddr::from(SocketAddrV4::new(own, 0)).into()).map_err(drop)?;
    let to = SocketAddr::from(SocketAddrV4::new(ip, port)).into();
    Ok(match socket.connect_timeout(&to, Duration::from_millis(700)) {
        Ok(()) => Some(true),
        Err(e) if e.kind() == std::io::ErrorKind::ConnectionRefused => Some(false),
        Err(_) => None,
    })
}
