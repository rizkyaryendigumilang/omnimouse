//! OmniMouse - Cross-Device KVM Network Engine (100% Native Rust)
//! Handles ultra-low latency (<1ms) TCP mouse/keyboard dispatch between computers.
//! Supports server (listener) and client (broadcaster) modes on port 15100,
//! plus zero-config UDP peer discovery on port 15101 across Wi-Fi, LAN, and Bluetooth PAN.

use std::collections::HashSet;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, ToSocketAddrs, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

#[cfg(windows)]
use windows_sys::Win32::System::SystemInformation::{
    ComputerNamePhysicalDnsHostname, GetComputerNameExW,
};
#[cfg(windows)]
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    mouse_event, MOUSEEVENTF_HWHEEL, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
    MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP,
    MOUSEEVENTF_WHEEL,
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

pub struct KVMManager {
    pub port: u16,
    on_toast: Option<ToastFn>,
    is_running: Arc<AtomicBool>,
    is_listening: Arc<AtomicBool>,
    is_client_active: Arc<AtomicBool>,
    active_tx: Arc<Mutex<Option<mpsc::SyncSender<String>>>>,
    connect_seq: Arc<AtomicU64>,
}

impl KVMManager {
    pub fn new(port: u16, on_toast: Option<ToastFn>) -> Self {
        Self {
            port,
            on_toast,
            is_running: Arc::new(AtomicBool::new(false)),
            is_listening: Arc::new(AtomicBool::new(false)),
            is_client_active: Arc::new(AtomicBool::new(false)),
            active_tx: Arc::new(Mutex::new(None)),
            connect_seq: Arc::new(AtomicU64::new(0)),
        }
    }

    pub fn is_listening(&self) -> bool {
        self.is_listening.load(Ordering::Relaxed)
    }

    pub fn start_server(&self) {
        if self.is_running.swap(true, Ordering::SeqCst) {
            return;
        }

        let running_tcp = Arc::clone(&self.is_running);
        let listening_flag = Arc::clone(&self.is_listening);
        let port = self.port;
        thread::spawn(move || {
            let listener = match TcpListener::bind(("0.0.0.0", port)) {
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
                    Ok((stream, _addr)) => {
                        let _ = stream.set_nonblocking(false);
                        let _ = stream.set_nodelay(true);
                        let run_conn = Arc::clone(&running_tcp);
                        thread::spawn(move || handle_incoming_connection(stream, run_conn));
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(60));
                    }
                    Err(_) => break,
                }
            }
            listening_flag.store(false, Ordering::SeqCst);
        });

        let running_udp = Arc::clone(&self.is_running);
        thread::spawn(move || {
            let sock = match UdpSocket::bind(("0.0.0.0", DISCOVERY_PORT)) {
                Ok(s) => s,
                Err(_) => return,
            };
            let _ = sock.set_read_timeout(Some(Duration::from_millis(400)));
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
    }

    pub fn stop(&self) {
        self.is_running.store(false, Ordering::SeqCst);
        self.is_listening.store(false, Ordering::SeqCst);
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

    pub fn disconnect_remote(&self) {
        self.connect_seq.fetch_add(1, Ordering::SeqCst);
        self.is_client_active.store(false, Ordering::SeqCst);
        if let Ok(mut guard) = self.active_tx.lock() {
            *guard = None;
        }
    }

    pub fn send_mouse_packet(&self, msg: &str) -> bool {
        if !self.is_client_active.load(Ordering::Relaxed) {
            return false;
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
    is_running: Arc<AtomicBool>,
    mut on_cmd: F,
) {
    let _ = stream.set_read_timeout(Some(Duration::from_millis(800)));
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    while is_running.load(Ordering::Relaxed) {
        let cap_left = 256usize.saturating_sub(line.len());
        if cap_left == 0 {
            break;
        }
        match (&mut reader).take(cap_left as u64).read_line(&mut line) {
            Ok(0) => {
                let trimmed = line.trim();
                if !trimmed.is_empty() {
                    on_cmd(trimmed);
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
                    if !trimmed.is_empty() {
                        on_cmd(trimmed);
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

fn handle_incoming_connection(stream: TcpStream, is_running: Arc<AtomicBool>) {
    handle_incoming_connection_with(stream, is_running, dispatch_remote_input);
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
                    let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
                    let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
                    let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1);
                    let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1);
                    let px = vx + ((nx.clamp(0, 10000) as i64 * (vw as i64 - 1)) / 10000) as i32;
                    let py = vy + ((ny.clamp(0, 10000) as i64 * (vh as i64 - 1)) / 10000) as i32;
                    SetCursorPos(px, py);
                }
            }
            "MOVE" if parts.len() >= 3 => {
                if let (Ok(x), Ok(y)) = (parts[1].parse::<i32>(), parts[2].parse::<i32>()) {
                    SetCursorPos(x, y);
                }
            }
            "LDOWN" => mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0),
            "LUP" => mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0),
            "RDOWN" => mouse_event(MOUSEEVENTF_RIGHTDOWN, 0, 0, 0, 0),
            "RUP" => mouse_event(MOUSEEVENTF_RIGHTUP, 0, 0, 0, 0),
            "MDOWN" => mouse_event(MOUSEEVENTF_MIDDLEDOWN, 0, 0, 0, 0),
            "MUP" => mouse_event(MOUSEEVENTF_MIDDLEUP, 0, 0, 0, 0),
            "WHEEL" if parts.len() >= 2 => {
                if let Ok(delta) = parts[1].parse::<i32>() {
                    mouse_event(MOUSEEVENTF_WHEEL, 0, 0, delta, 0);
                }
            }
            "HWHEEL" if parts.len() >= 2 => {
                if let Ok(delta) = parts[1].parse::<i32>() {
                    mouse_event(MOUSEEVENTF_HWHEEL, 0, 0, delta, 0);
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
        let handle = thread::spawn(move || {
            let (stream, _) = srv.accept().unwrap();
            handle_incoming_connection(stream, r_srv);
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
        let handle = thread::spawn(move || {
            let (stream, _) = srv.accept().unwrap();
            handle_incoming_connection_with(stream, r_srv, |cmd| {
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
}
