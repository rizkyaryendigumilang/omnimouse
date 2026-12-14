//! OmniMouse - Cross-Device KVM Network Engine (100% Native Rust)
//! Handles ultra-low latency (<1ms) TCP mouse/keyboard dispatch between computers.
//! Supports server (listener) and client (broadcaster) modes on port 15100,
//! plus zero-config UDP peer discovery on port 15101 across Wi-Fi, LAN, and Bluetooth PAN.

use std::collections::HashSet;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU64, AtomicU8, Ordering};
use std::sync::{mpsc, Arc, Mutex, RwLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

#[cfg(windows)]
use windows_sys::Win32::System::SystemInformation::{
    ComputerNamePhysicalDnsHostname, GetComputerNameExW,
};
#[cfg(windows)]
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_MOUSE, MOUSEEVENTF_HWHEEL, MOUSEEVENTF_LEFTDOWN,
    MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_RIGHTDOWN,
    MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_WHEEL, MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, MOUSEINPUT,
};
#[cfg(windows)]
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, SetCursorPos, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
    SM_YVIRTUALSCREEN,
};

pub const KVM_DEFAULT_PORT: u16 = 15100;
pub const DISCOVERY_PORT: u16 = 15101;

#[derive(Debug, Clone)]
pub struct DiscoveredPeer {
    pub name: String,
    pub ip: String,
}

#[cfg(windows)]
pub fn get_hostname() -> String {
    unsafe {
        let mut size: u32 = 256;
        let mut buf = vec![0u16; size as usize];
        if GetComputerNameExW(ComputerNamePhysicalDnsHostname, buf.as_mut_ptr(), &mut size) != 0 {
            let s = String::from_utf16_lossy(&buf[..size as usize]);
            if !s.is_empty() {
                return s;
            }
        }
    }
    std::env::var("COMPUTERNAME").unwrap_or_else(|_| "OmniMouse-PC".into())
}

#[cfg(not(windows))]
pub fn get_hostname() -> String {
    if let Ok(h) = std::fs::read_to_string("/etc/hostname") {
        let t = h.trim().to_string();
        if !t.is_empty() {
            return t;
        }
    }
    if let Ok(out) = std::process::Command::new("hostname").output() {
        let t = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !t.is_empty() {
            return t;
        }
    }
    std::env::var("HOSTNAME").unwrap_or_else(|_| "OmniMouse-Host".into())
}

pub fn get_local_ips() -> Vec<String> {
    let mut ips: Vec<String> = Vec::new();
    let host = get_hostname();

    if let Ok(addrs) = (host.as_str(), 0).to_socket_addrs() {
        for addr in addrs {
            if let IpAddr::V4(v4) = addr.ip() {
                let s = v4.to_string();
                if !s.starts_with("127.") && !ips.contains(&s) {
                    ips.push(s);
                }
            }
        }
    }

    if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("8.8.8.8:80").is_ok() {
            if let Ok(local) = sock.local_addr() {
                if let IpAddr::V4(v4) = local.ip() {
                    let s = v4.to_string();
                    if !s.starts_with("127.") && !ips.contains(&s) {
                        ips.insert(0, s);
                    }
                }
            }
        }
    }

    if ips.is_empty() {
        ips.push("127.0.0.1".into());
    }
    ips
}

pub fn discover_peers(timeout: Duration) -> Vec<DiscoveredPeer> {
    let mut peers: Vec<DiscoveredPeer> = Vec::new();
    let own_host = get_hostname();
    let non_loopback_ips: HashSet<String> = get_local_ips()
        .into_iter()
        .filter(|ip| !ip.starts_with("127."))
        .collect();

    let sock = match UdpSocket::bind("0.0.0.0:0") {
        Ok(s) => s,
        Err(_) => return peers,
    };
    let _ = sock.set_broadcast(true);
    let _ = sock.set_read_timeout(Some(Duration::from_millis(250)));

    let msg = b"OMNIMOUSE_DISCOVER";
    let mut targets: Vec<String> = vec!["255.255.255.255".into()];
    for ip in &non_loopback_ips {
        let parts: Vec<&str> = ip.split('.').collect();
        if parts.len() == 4 {
            targets.push(format!("{}.{}.{}.255", parts[0], parts[1], parts[2]));
        }
    }

    for target in &targets {
        let _ = sock.send_to(msg, format!("{}:{}", target, DISCOVERY_PORT));
    }

    let deadline = Instant::now() + timeout;
    let mut buf = [0u8; 1024];
    while Instant::now() < deadline {
        match sock.recv_from(&mut buf) {
            Ok((n, addr)) => {
                let text = String::from_utf8_lossy(&buf[..n]).trim().to_string();
                if let Some(rest) = text.strip_prefix("OMNIMOUSE_ANNOUNCE:") {
                    if let Some((p_name, p_ip)) = rest.rsplit_once(':') {
                        let sender_ip = addr.ip().to_string();
                        let is_self = non_loopback_ips.contains(&sender_ip)
                            || (!p_ip.starts_with("127.") && non_loopback_ips.contains(p_ip))
                            || ((sender_ip.starts_with("127.") || p_ip.starts_with("127."))
                                && p_name == own_host);
                        if !is_self {
                            let actual_ip = if !sender_ip.starts_with("127.") {
                                sender_ip
                            } else {
                                p_ip.to_string()
                            };
                            if !actual_ip.starts_with("127.") && !peers.iter().any(|p| p.ip == actual_ip) {
                                peers.push(DiscoveredPeer {
                                    name: p_name.to_string(),
                                    ip: actual_ip,
                                });
                            }
                        }
                    }
                }
            }
            Err(ref e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                continue;
            }
            Err(_) => break,
        }
    }

    peers
}

pub fn ping_target(ip: &str, port: u16, timeout_ms: u64) -> bool {
    if let Ok(ipv4) = ip.trim().parse::<Ipv4Addr>() {
        let addr = SocketAddr::new(IpAddr::V4(ipv4), port);
        return TcpStream::connect_timeout(&addr, Duration::from_millis(timeout_ms)).is_ok();
    }
    if let Ok(mut addrs) = (ip.trim(), port).to_socket_addrs() {
        if let Some(addr) = addrs.next() {
            return TcpStream::connect_timeout(&addr, Duration::from_millis(timeout_ms)).is_ok();
        }
    }
    false
}

pub type ToastFn = Arc<dyn Fn(&str, &str) + Send + Sync>;
pub type DisconnectFn = Arc<dyn Fn() + Send + Sync>;

#[derive(Debug, Clone, Default)]
pub struct KvmServerPolicy {
    pub pairing_key: String,
    pub allowed_peers: Vec<String>,
}

pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub fn scale_norm_coord(norm: i32, origin: i64, span: i64) -> i64 {
    let clamped = norm.clamp(0, 10000) as i64;
    let effective = (span - 1).max(1);
    origin + (clamped * effective) / 10000
}

pub fn is_peer_ip_allowed(peer_ip: IpAddr, allowed_peers: &[String]) -> bool {
    if peer_ip.is_loopback() {
        return true;
    }
    allowed_peers.iter().any(|entry| {
        entry
            .trim()
            .parse::<IpAddr>()
            .map(|ip| ip == peer_ip)
            .unwrap_or(false)
    })
}

struct ServerHandles {
    run_flag: Arc<AtomicBool>,
    tcp_join: Option<JoinHandle<()>>,
    udp_join: Option<JoinHandle<()>>,
}

pub struct KVMManager {
    pub port: u16,
    active_port: Arc<AtomicU16>,
    on_toast: Option<ToastFn>,
    on_disconnect: Arc<RwLock<Option<DisconnectFn>>>,
    policy: Arc<RwLock<KvmServerPolicy>>,
    server: Arc<Mutex<Option<ServerHandles>>>,
    is_listening: Arc<AtomicBool>,
    is_client_active: Arc<AtomicBool>,
    active_tx: Arc<Mutex<Option<mpsc::SyncSender<String>>>>,
    connect_seq: Arc<AtomicU64>,
    held_buttons: Arc<AtomicU8>,
}

impl KVMManager {
    pub fn new(port: u16, on_toast: Option<ToastFn>) -> Self {
        let p = if port == 0 { KVM_DEFAULT_PORT } else { port };
        Self {
            port: p,
            active_port: Arc::new(AtomicU16::new(p)),
            on_toast,
            on_disconnect: Arc::new(RwLock::new(None)),
            policy: Arc::new(RwLock::new(KvmServerPolicy::default())),
            server: Arc::new(Mutex::new(None)),
            is_listening: Arc::new(AtomicBool::new(false)),
            is_client_active: Arc::new(AtomicBool::new(false)),
            active_tx: Arc::new(Mutex::new(None)),
            connect_seq: Arc::new(AtomicU64::new(0)),
            held_buttons: Arc::new(AtomicU8::new(0)),
        }
    }

    pub fn set_on_disconnect(&self, cb: DisconnectFn) {
        if let Ok(mut g) = self.on_disconnect.write() {
            *g = Some(cb);
        }
    }

    pub fn is_listening(&self) -> bool {
        self.is_listening.load(Ordering::Relaxed)
    }

    pub fn listening_port(&self) -> u16 {
        self.active_port.load(Ordering::Relaxed)
    }

    pub fn start_server(&self) {
        let port = self.port;
        let policy = self.policy.read().map(|p| p.clone()).unwrap_or_default();
        self.sync_server(true, port, policy.pairing_key, policy.allowed_peers);
    }

    /// Synchronizes server enabled state, TCP listen port, pairing key, and allowed peer IPs.
    pub fn sync_server(
        &self,
        enabled: bool,
        port: u16,
        pairing_key: String,
        allowed_peers: Vec<String>,
    ) {
        let target_port = if port == 0 { KVM_DEFAULT_PORT } else { port };
        if let Ok(mut p) = self.policy.write() {
            p.pairing_key = pairing_key.trim().to_string();
            p.allowed_peers = allowed_peers;
        }

        let mut srv_guard = match self.server.lock() {
            Ok(g) => g,
            Err(_) => return,
        };

        if !enabled {
            Self::stop_handles_locked(&mut srv_guard, &self.is_listening);
            drop(srv_guard);
            self.disconnect_remote();
            return;
        }

        if let Some(ref handles) = *srv_guard {
            if handles.run_flag.load(Ordering::Relaxed)
                && self.active_port.load(Ordering::Relaxed) == target_port
            {
                return;
            }
        }

        Self::stop_handles_locked(&mut srv_guard, &self.is_listening);
        self.active_port.store(target_port, Ordering::SeqCst);

        let run_flag = Arc::new(AtomicBool::new(true));
        let running_tcp = Arc::clone(&run_flag);
        let listening_flag = Arc::clone(&self.is_listening);
        let policy_arc = Arc::clone(&self.policy);
        let toast_srv = self.on_toast.clone();
        let last_block_toast = Arc::new(Mutex::new(Instant::now() - Duration::from_secs(30)));

        let tcp_join = thread::spawn(move || {
            let listener = match TcpListener::bind(("0.0.0.0", target_port)) {
                Ok(l) => {
                    listening_flag.store(true, Ordering::SeqCst);
                    l
                }
                Err(_) => {
                    listening_flag.store(false, Ordering::SeqCst);
                    running_tcp.store(false, Ordering::SeqCst);
                    return;
                }
            };
            let _ = listener.set_nonblocking(true);

            while running_tcp.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, addr)) => {
                        let _ = stream.set_nonblocking(false);
                        let _ = stream.set_nodelay(true);
                        let run_conn = Arc::clone(&running_tcp);
                        let pol = Arc::clone(&policy_arc);
                        let t_cb = toast_srv.clone();
                        let t_rate = Arc::clone(&last_block_toast);
                        thread::spawn(move || {
                            handle_incoming_connection(stream, addr, run_conn, pol, t_cb, t_rate)
                        });
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(60));
                    }
                    Err(_) => break,
                }
            }
            listening_flag.store(false, Ordering::SeqCst);
        });

        let running_udp = Arc::clone(&run_flag);
        let udp_join = thread::spawn(move || {
            let sock = match UdpSocket::bind(("0.0.0.0", DISCOVERY_PORT)) {
                Ok(s) => s,
                Err(_) => return,
            };
            let _ = sock.set_read_timeout(Some(Duration::from_millis(200)));
            let hostname = get_hostname();
            let mut buf = [0u8; 512];

            while running_udp.load(Ordering::Relaxed) {
                match sock.recv_from(&mut buf) {
                    Ok((n, addr)) => {
                        if &buf[..n] == b"OMNIMOUSE_DISCOVER" {
                            let local_ips = get_local_ips();
                            let chosen_ip = local_ips
                                .first()
                                .cloned()
                                .unwrap_or_else(|| "127.0.0.1".into());
                            let reply = format!("OMNIMOUSE_ANNOUNCE:{}:{}", hostname, chosen_ip);
                            let _ = sock.send_to(reply.as_bytes(), addr);
                        }
                    }
                    Err(ref e)
                        if e.kind() == std::io::ErrorKind::WouldBlock
                            || e.kind() == std::io::ErrorKind::TimedOut =>
                    {
                        continue;
                    }
                    Err(_) => break,
                }
            }
        });

        *srv_guard = Some(ServerHandles {
            run_flag,
            tcp_join: Some(tcp_join),
            udp_join: Some(udp_join),
        });
    }

    fn stop_handles_locked(slot: &mut Option<ServerHandles>, listening_flag: &Arc<AtomicBool>) {
        if let Some(mut handles) = slot.take() {
            handles.run_flag.store(false, Ordering::SeqCst);
            listening_flag.store(false, Ordering::SeqCst);
            if let Some(j) = handles.tcp_join.take() {
                let _ = j.join();
            }
            if let Some(j) = handles.udp_join.take() {
                let _ = j.join();
            }
        }
    }

    pub fn stop(&self) {
        if let Ok(mut g) = self.server.lock() {
            Self::stop_handles_locked(&mut g, &self.is_listening);
        }
        self.disconnect_remote();
    }

    pub fn is_client_active(&self) -> bool {
        self.is_client_active.load(Ordering::Relaxed)
    }

    pub fn connect_to_remote<F1, F2>(&self, ip: String, port: u16, on_success: F1, on_fail: F2)
    where
        F1: FnOnce(&str) + Send + 'static,
        F2: FnOnce(&str, &str) + Send + 'static,
    {
        let target_port = if port == 0 { self.port } else { port };
        let tx_slot = Arc::clone(&self.active_tx);
        let client_active = Arc::clone(&self.is_client_active);
        let seq_arc = Arc::clone(&self.connect_seq);
        let toast_cb = self.on_toast.clone();
        let disc_cb_arc = Arc::clone(&self.on_disconnect);
        let pairing_key = self
            .policy
            .read()
            .map(|p| p.pairing_key.clone())
            .unwrap_or_default();
        let my_seq = seq_arc.fetch_add(1, Ordering::SeqCst) + 1;
        client_active.store(false, Ordering::SeqCst);
        if let Ok(mut guard) = tx_slot.lock() {
            *guard = None;
        }

        thread::spawn(move || {
            let resolved = (ip.as_str(), target_port)
                .to_socket_addrs()
                .ok()
                .and_then(|mut it| it.next());

            let stream_res = match resolved {
                Some(addr) => TcpStream::connect_timeout(&addr, Duration::from_secs(2)),
                None => Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    "Invalid IP address",
                )),
            };

            if seq_arc.load(Ordering::SeqCst) != my_seq {
                return;
            }

            match stream_res {
                Ok(mut stream) => {
                    let _ = stream.set_nodelay(true);
                    let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));
                    if !pairing_key.is_empty() {
                        let auth_line = format!("AUTH {}\n", pairing_key);
                        if stream.write_all(auth_line.as_bytes()).is_err() {
                            on_fail(&ip, "Auth handshake failed");
                            return;
                        }
                    }
                    let (tx, rx) = mpsc::sync_channel::<String>(128);
                    if let Ok(mut guard) = tx_slot.lock() {
                        if seq_arc.load(Ordering::SeqCst) != my_seq {
                            return;
                        }
                        *guard = Some(tx);
                    }
                    client_active.store(true, Ordering::SeqCst);
                    on_success(&ip);

                    let w_active = Arc::clone(&client_active);
                    let w_slot = Arc::clone(&tx_slot);
                    let w_seq = Arc::clone(&seq_arc);
                    while let Ok(pkt) = rx.recv() {
                        if w_seq.load(Ordering::SeqCst) != my_seq {
                            break;
                        }
                        let payload = format!("{}\n", pkt);
                        if stream.write_all(payload.as_bytes()).is_err() {
                            if w_seq.load(Ordering::SeqCst) == my_seq {
                                w_active.store(false, Ordering::SeqCst);
                                if let Ok(mut guard) = w_slot.lock() {
                                    *guard = None;
                                }
                                if let Ok(g) = disc_cb_arc.read() {
                                    if let Some(ref dcb) = *g {
                                        dcb();
                                    }
                                }
                                if let Some(ref cb) = toast_cb {
                                    cb("Remote Connection Lost", "Reverted to Local PC");
                                }
                            }
                            break;
                        }
                    }
                }
                Err(e) => {
                    on_fail(&ip, &e.to_string());
                }
            }
        });
    }

    fn release_held_remote_buttons_locked(&self, tx_opt: &Option<mpsc::SyncSender<String>>) {
        let held = self.held_buttons.swap(0, Ordering::SeqCst);
        if held == 0 {
            return;
        }
        if let Some(ref tx) = *tx_opt {
            for (bit, pkt) in [
                (1u8, "LUP"),
                (2u8, "RUP"),
                (4u8, "MUP"),
                (8u8, "X1UP"),
                (16u8, "X2UP"),
            ] {
                if (held & bit) != 0 {
                    let _ = tx.try_send(pkt.to_string());
                }
            }
        }
    }

    pub fn disconnect_remote(&self) {
        self.connect_seq.fetch_add(1, Ordering::SeqCst);
        self.is_client_active.store(false, Ordering::SeqCst);
        if let Ok(mut guard) = self.active_tx.lock() {
            self.release_held_remote_buttons_locked(&guard);
            *guard = None;
        }
    }

    pub fn send_mouse_packet(&self, msg: &str) -> bool {
        if !self.is_client_active.load(Ordering::Relaxed) {
            return false;
        }
        match msg {
            "LDOWN" => {
                self.held_buttons.fetch_or(1, Ordering::Relaxed);
            }
            "LUP" => {
                self.held_buttons.fetch_and(!1, Ordering::Relaxed);
            }
            "RDOWN" => {
                self.held_buttons.fetch_or(2, Ordering::Relaxed);
            }
            "RUP" => {
                self.held_buttons.fetch_and(!2, Ordering::Relaxed);
            }
            "MDOWN" => {
                self.held_buttons.fetch_or(4, Ordering::Relaxed);
            }
            "MUP" => {
                self.held_buttons.fetch_and(!4, Ordering::Relaxed);
            }
            "X1DOWN" => {
                self.held_buttons.fetch_or(8, Ordering::Relaxed);
            }
            "X1UP" => {
                self.held_buttons.fetch_and(!8, Ordering::Relaxed);
            }
            "X2DOWN" => {
                self.held_buttons.fetch_or(16, Ordering::Relaxed);
            }
            "X2UP" => {
                self.held_buttons.fetch_and(!16, Ordering::Relaxed);
            }
            _ => {}
        }
        let Ok(guard) = self.active_tx.lock() else {
            return false;
        };
        let Some(ref tx) = *guard else {
            return false;
        };
        match tx.try_send(msg.to_string()) {
            Ok(()) => true,
            Err(mpsc::TrySendError::Full(_)) => true, // drop excess move frame cleanly without blocking hook
            Err(mpsc::TrySendError::Disconnected(_)) => {
                drop(guard);
                self.disconnect_remote();
                if let Ok(g) = self.on_disconnect.read() {
                    if let Some(ref dcb) = *g {
                        dcb();
                    }
                }
                if let Some(ref cb) = self.on_toast {
                    cb("Remote Connection Lost", "Reverted to Local PC");
                }
                false
            }
        }
    }
}

fn handle_incoming_connection_with<F: FnMut(&str)>(
    stream: TcpStream,
    peer_ip: IpAddr,
    is_running: Arc<AtomicBool>,
    policy: Arc<RwLock<KvmServerPolicy>>,
    on_toast: Option<ToastFn>,
    last_block_toast: Arc<Mutex<Instant>>,
    mut on_cmd: F,
) {
    let pol_snap = policy.read().map(|p| p.clone()).unwrap_or_default();
    let is_loopback = peer_ip.is_loopback();
    let mut authenticated = is_loopback
        || (pol_snap.pairing_key.is_empty()
            && is_peer_ip_allowed(peer_ip, &pol_snap.allowed_peers));

    if !authenticated && pol_snap.pairing_key.is_empty() {
        if let Some(ref cb) = on_toast {
            let allow_toast = last_block_toast
                .lock()
                .map(|mut last| {
                    let now = Instant::now();
                    if now.duration_since(*last) >= Duration::from_secs(10) {
                        *last = now;
                        true
                    } else {
                        false
                    }
                })
                .unwrap_or(false);
            if allow_toast {
                cb(
                    &format!("Blocked KVM from {}", peer_ip),
                    "Add peer IP in Devices tab or set Pairing Key",
                );
            }
        }
        return;
    }

    let _ = stream.set_read_timeout(Some(Duration::from_millis(800)));
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    let mut dispatch = |trimmed: &str| {
        if !authenticated {
            if let Some(token) = trimmed.strip_prefix("AUTH ") {
                if constant_time_eq(token.trim().as_bytes(), pol_snap.pairing_key.as_bytes()) {
                    authenticated = true;
                    return true;
                }
            }
            return false;
        }
        if !trimmed.starts_with("AUTH ") {
            on_cmd(trimmed);
        }
        true
    };

    while is_running.load(Ordering::Relaxed) {
        let cap_left = 256usize.saturating_sub(line.len());
        if cap_left == 0 {
            break;
        }
        match (&mut reader).take(cap_left as u64).read_line(&mut line) {
            Ok(0) => {
                let trimmed = line.trim();
                if !trimmed.is_empty() {
                    let _ = dispatch(trimmed);
                }
                break;
            }
            Ok(_) => {
                if !line.ends_with('\n') && line.len() >= 256 {
                    // Drop oversized malformed command without unbounded buffering
                    break;
                }
                if line.ends_with('\n') {
                    let trimmed = line.trim();
                    if !trimmed.is_empty() && !dispatch(trimmed) {
                        break;
                    }
                    line.clear();
                }
            }
            Err(ref e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                continue;
            }
            Err(_) => break,
        }
    }
}

fn handle_incoming_connection(
    stream: TcpStream,
    addr: SocketAddr,
    is_running: Arc<AtomicBool>,
    policy: Arc<RwLock<KvmServerPolicy>>,
    on_toast: Option<ToastFn>,
    last_block_toast: Arc<Mutex<Instant>>,
) {
    handle_incoming_connection_with(
        stream,
        addr.ip(),
        is_running,
        policy,
        on_toast,
        last_block_toast,
        dispatch_remote_input,
    );
    #[cfg(not(windows))]
    crate::platform::current::on_kvm_client_disconnect();
}

#[cfg(windows)]
fn send_win_mouse(flags: u32, mouse_data: u32) {
    let inp = INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: mouse_data,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    };
    unsafe {
        SendInput(1, &inp, std::mem::size_of::<INPUT>() as i32);
    }
}

#[cfg(windows)]
pub fn dispatch_remote_input(cmd: &str) {
    let parts: Vec<&str> = cmd.split_whitespace().collect();
    if parts.is_empty() {
        return;
    }
    unsafe {
        match parts[0] {
            "NMOVE" if parts.len() >= 3 => {
                if let (Ok(nx), Ok(ny)) = (parts[1].parse::<i32>(), parts[2].parse::<i32>()) {
                    let vx = GetSystemMetrics(SM_XVIRTUALSCREEN) as i64;
                    let vy = GetSystemMetrics(SM_YVIRTUALSCREEN) as i64;
                    let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN) as i64;
                    let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN) as i64;
                    let px = scale_norm_coord(nx, vx, vw) as i32;
                    let py = scale_norm_coord(ny, vy, vh) as i32;
                    SetCursorPos(px, py);
                }
            }
            "MOVE" if parts.len() >= 3 => {
                if let (Ok(x), Ok(y)) = (parts[1].parse::<i32>(), parts[2].parse::<i32>()) {
                    SetCursorPos(x, y);
                }
            }
            "LDOWN" => send_win_mouse(MOUSEEVENTF_LEFTDOWN, 0),
            "LUP" => send_win_mouse(MOUSEEVENTF_LEFTUP, 0),
            "RDOWN" => send_win_mouse(MOUSEEVENTF_RIGHTDOWN, 0),
            "RUP" => send_win_mouse(MOUSEEVENTF_RIGHTUP, 0),
            "MDOWN" => send_win_mouse(MOUSEEVENTF_MIDDLEDOWN, 0),
            "MUP" => send_win_mouse(MOUSEEVENTF_MIDDLEUP, 0),
            "X1DOWN" => send_win_mouse(MOUSEEVENTF_XDOWN, 1),
            "X1UP" => send_win_mouse(MOUSEEVENTF_XUP, 1),
            "X2DOWN" => send_win_mouse(MOUSEEVENTF_XDOWN, 2),
            "X2UP" => send_win_mouse(MOUSEEVENTF_XUP, 2),
            "WHEEL" if parts.len() >= 2 => {
                if let Ok(delta) = parts[1].parse::<i32>() {
                    send_win_mouse(MOUSEEVENTF_WHEEL, delta as u32);
                }
            }
            "HWHEEL" if parts.len() >= 2 => {
                if let Ok(delta) = parts[1].parse::<i32>() {
                    send_win_mouse(MOUSEEVENTF_HWHEEL, delta as u32);
                }
            }
            _ => {}
        }
    }
}

#[cfg(not(windows))]
pub fn dispatch_remote_input(cmd: &str) {
    let parts: Vec<&str> = cmd.split_whitespace().collect();
    if parts.is_empty() {
        return;
    }
    crate::platform::current::inject_remote_input(&parts);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_kvm_tcp_server_and_ping() {
        let port = 15118;
        let kvm = KVMManager::new(port, None);
        kvm.start_server();
        thread::sleep(Duration::from_millis(120));
        assert!(ping_target("127.0.0.1", port, 500));
        kvm.stop();
    }

    #[test]
    fn test_local_ips_and_hostname() {
        let host = get_hostname();
        assert!(!host.is_empty());
        let ips = get_local_ips();
        assert!(!ips.is_empty());
    }

    #[test]
    fn test_kvm_disconnect_cancels_inflight_connect_and_drops_oversized_line() {
        use std::io::Read;
        use std::sync::atomic::AtomicBool;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);

        let kvm = KVMManager::new(port, None);
        let fired = Arc::new(AtomicBool::new(false));
        let f_ok = Arc::clone(&fired);
        let f_err = Arc::clone(&fired);
        kvm.connect_to_remote(
            "127.0.0.1".into(),
            port,
            move |_| f_ok.store(true, Ordering::SeqCst),
            move |_, _| f_err.store(true, Ordering::SeqCst),
        );
        kvm.disconnect_remote();
        thread::sleep(Duration::from_millis(80));
        assert!(!fired.load(Ordering::SeqCst));
        assert!(!kvm.is_client_active());

        // Verify incoming handler terminates on oversized unterminated line
        let srv = TcpListener::bind("127.0.0.1:0").unwrap();
        let srv_port = srv.local_addr().unwrap().port();
        let running = Arc::new(AtomicBool::new(true));
        let r_srv = Arc::clone(&running);
        let pol = Arc::new(RwLock::new(KvmServerPolicy::default()));
        let t_rate = Arc::new(Mutex::new(Instant::now() - Duration::from_secs(30)));
        let handle = thread::spawn(move || {
            let (stream, addr) = srv.accept().unwrap();
            handle_incoming_connection(stream, addr, r_srv, pol, None, t_rate);
        });

        let mut cli = TcpStream::connect(("127.0.0.1", srv_port)).unwrap();
        let _ = cli.set_read_timeout(Some(Duration::from_secs(1)));
        let oversized = vec![b'A'; 512];
        let _ = cli.write_all(&oversized);
        let mut buf = [0u8; 8];
        let _ = cli.read(&mut buf);
        running.store(false, Ordering::SeqCst);
        let _ = handle.join();
    }

    #[test]
    fn test_kvm_preserves_partial_command_across_read_timeout() {
        let srv = TcpListener::bind("127.0.0.1:0").unwrap();
        let srv_port = srv.local_addr().unwrap().port();
        let running = Arc::new(AtomicBool::new(true));
        let r_srv = Arc::clone(&running);
        let cmds = Arc::new(Mutex::new(Vec::<String>::new()));
        let c_srv = Arc::clone(&cmds);
        let pol = Arc::new(RwLock::new(KvmServerPolicy::default()));
        let t_rate = Arc::new(Mutex::new(Instant::now() - Duration::from_secs(30)));
        let handle = thread::spawn(move || {
            let (stream, addr) = srv.accept().unwrap();
            handle_incoming_connection_with(stream, addr.ip(), r_srv, pol, None, t_rate, |cmd| {
                c_srv.lock().unwrap().push(cmd.to_string());
            });
        });

        let mut cli = TcpStream::connect(("127.0.0.1", srv_port)).unwrap();
        cli.write_all(b"MOVE 10").unwrap();
        thread::sleep(Duration::from_millis(900));
        cli.write_all(b"0 200\n").unwrap();
        drop(cli);
        thread::sleep(Duration::from_millis(120));
        running.store(false, Ordering::SeqCst);
        let _ = handle.join();

        assert_eq!(*cmds.lock().unwrap(), vec!["MOVE 100 200".to_string()]);
    }

    #[test]
    fn test_kvm_peer_auth_and_enable_gating() {
        let lan_ip: IpAddr = "192.168.1.55".parse().unwrap();
        let stranger_ip: IpAddr = "192.168.1.99".parse().unwrap();
        let loop_ip: IpAddr = "127.0.0.1".parse().unwrap();
        let allowed = vec!["127.0.0.1".to_string(), "192.168.1.55".to_string()];

        assert!(is_peer_ip_allowed(loop_ip, &[]));
        assert!(is_peer_ip_allowed(lan_ip, &allowed));
        assert!(!is_peer_ip_allowed(stranger_ip, &allowed));
        assert!(constant_time_eq(b"secret123", b"secret123"));
        assert!(!constant_time_eq(b"secret123", b"secret124"));
        assert_eq!(scale_norm_coord(5000, -1920, 3840), -1);

        // Verify unauthenticated stranger is blocked when pairing key is set,
        // and valid AUTH unlocks commands.
        let srv = TcpListener::bind("127.0.0.1:0").unwrap();
        let srv_port = srv.local_addr().unwrap().port();
        let running = Arc::new(AtomicBool::new(true));
        let pol = Arc::new(RwLock::new(KvmServerPolicy {
            pairing_key: "pin-9042".into(),
            allowed_peers: vec![],
        }));
        let t_rate = Arc::new(Mutex::new(Instant::now() - Duration::from_secs(30)));
        let cmds = Arc::new(Mutex::new(Vec::<String>::new()));

        let r1 = Arc::clone(&running);
        let p1 = Arc::clone(&pol);
        let tr1 = Arc::clone(&t_rate);
        let c1 = Arc::clone(&cmds);
        let h1 = thread::spawn(move || {
            let (s, _) = srv.accept().unwrap();
            handle_incoming_connection_with(s, stranger_ip, r1, p1, None, tr1, |cmd| {
                c1.lock().unwrap().push(cmd.to_string());
            });
            let (s2, _) = srv.accept().unwrap();
            handle_incoming_connection_with(
                s2,
                stranger_ip,
                Arc::clone(&running),
                Arc::clone(&pol),
                None,
                Arc::clone(&t_rate),
                |cmd| c1.lock().unwrap().push(cmd.to_string()),
            );
        });

        let mut bad = TcpStream::connect(("127.0.0.1", srv_port)).unwrap();
        let _ = bad.write_all(b"LDOWN\n");
        thread::sleep(Duration::from_millis(80));
        drop(bad);

        let mut good = TcpStream::connect(("127.0.0.1", srv_port)).unwrap();
        good.write_all(b"AUTH pin-9042\nLDOWN\n").unwrap();
        thread::sleep(Duration::from_millis(80));
        drop(good);
        let _ = h1.join();

        assert_eq!(*cmds.lock().unwrap(), vec!["LDOWN".to_string()]);

        // Verify sync_server toggles listening on and off cleanly on chosen port
        let probe = TcpListener::bind("127.0.0.1:0").unwrap();
        let test_port = probe.local_addr().unwrap().port();
        drop(probe);
        let mgr = KVMManager::new(test_port, None);
        mgr.sync_server(true, test_port, String::new(), vec![]);
        thread::sleep(Duration::from_millis(100));
        assert!(mgr.is_listening());
        assert_eq!(mgr.listening_port(), test_port);
        mgr.sync_server(false, test_port, String::new(), vec![]);
        assert!(!mgr.is_listening());
    }
}
