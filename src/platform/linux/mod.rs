//! Linux Native Platform Backend (X11/Wayland KVM Input Dispatch + XDG + Sequoia UI)

use crate::config::load_config;
use crate::network_kvm::{scale_norm_coord, KVMManager, KVM_DEFAULT_PORT};
use crate::platform::unix_gui;
use std::io::Write;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::time::{Duration, Instant};

static XDO_PIPE: OnceLock<Mutex<Option<Child>>> = OnceLock::new();
static SCREEN_CACHE: OnceLock<Mutex<(Instant, (i64, i64))>> = OnceLock::new();
static BTN1_DOWN: AtomicBool = AtomicBool::new(false);
static BTN2_DOWN: AtomicBool = AtomicBool::new(false);
static BTN3_DOWN: AtomicBool = AtomicBool::new(false);
static BTN4_DOWN: AtomicBool = AtomicBool::new(false);
static BTN5_DOWN: AtomicBool = AtomicBool::new(false);

fn try_xdotool_pipe(cmd_line: &str) -> bool {
    let lock = XDO_PIPE.get_or_init(|| Mutex::new(None));
    let Ok(mut guard) = lock.lock() else {
        return false;
    };
    for _attempt in 0..2 {
        if guard.is_none() {
            if let Ok(child) = Command::new("xdotool")
                .arg("-")
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
            {
                *guard = Some(child);
            }
        }
        if let Some(ref mut child) = *guard {
            if let Some(ref mut stdin) = child.stdin {
                if writeln!(stdin, "{}", cmd_line).is_ok() && stdin.flush().is_ok() {
                    return true;
                }
            }
            let _ = child.kill();
            let _ = child.wait();
            *guard = None;
        }
    }
    false
}

fn run_ydotool(args: &[&str]) -> bool {
    Command::new("ydotool")
        .args(args)
        .status()
        .is_ok_and(|s| s.success())
}

fn dispatch_x_or_y(xdo_line: &str, ydo: &[&str]) {
    if !try_xdotool_pipe(xdo_line) {
        let _ = run_ydotool(ydo);
    }
}

/// Releases any held buttons when a KVM TCP client disconnects unexpectedly.
pub fn on_kvm_client_disconnect() {
    if BTN1_DOWN.swap(false, Ordering::SeqCst) {
        dispatch_x_or_y("mouseup 1", &["click", "0x80"]);
    }
    if BTN2_DOWN.swap(false, Ordering::SeqCst) {
        dispatch_x_or_y("mouseup 3", &["click", "0x81"]);
    }
    if BTN3_DOWN.swap(false, Ordering::SeqCst) {
        dispatch_x_or_y("mouseup 2", &["click", "0x82"]);
    }
    if BTN4_DOWN.swap(false, Ordering::SeqCst) {
        let _ = try_xdotool_pipe("mouseup 8");
    }
    if BTN5_DOWN.swap(false, Ordering::SeqCst) {
        let _ = try_xdotool_pipe("mouseup 9");
    }
}

/// Injects incoming remote KVM mouse events on Linux (persistent xdotool pipe, ydotool fallback).
pub fn inject_remote_input(parts: &[&str]) {
    if parts.is_empty() {
        return;
    }
    match parts[0] {
        "NMOVE" if parts.len() >= 3 => {
            if let (Ok(nx), Ok(ny)) = (parts[1].parse::<i32>(), parts[2].parse::<i32>()) {
                let (w, h) = get_linux_screen_size();
                let sx = scale_norm_coord(nx, 0, w);
                let sy = scale_norm_coord(ny, 0, h);
                let sx_s = sx.to_string();
                let sy_s = sy.to_string();
                dispatch_x_or_y(
                    &format!("mousemove -- {} {}", sx, sy),
                    &["mousemove", "--absolute", "-x", &sx_s, "-y", &sy_s],
                );
            }
        }
        "MOVE" if parts.len() >= 3 => {
            if let (Ok(x), Ok(y)) = (parts[1].parse::<i32>(), parts[2].parse::<i32>()) {
                let sx_s = x.to_string();
                let sy_s = y.to_string();
                dispatch_x_or_y(
                    &format!("mousemove -- {} {}", x, y),
                    &["mousemove", "--absolute", "-x", &sx_s, "-y", &sy_s],
                );
            }
        }
        "LDOWN" => {
            BTN1_DOWN.store(true, Ordering::Relaxed);
            dispatch_x_or_y("mousedown 1", &["click", "0x40"]);
        }
        "LUP" => {
            BTN1_DOWN.store(false, Ordering::Relaxed);
            dispatch_x_or_y("mouseup 1", &["click", "0x80"]);
        }
        "RDOWN" => {
            BTN2_DOWN.store(true, Ordering::Relaxed);
            dispatch_x_or_y("mousedown 3", &["click", "0x41"]);
        }
        "RUP" => {
            BTN2_DOWN.store(false, Ordering::Relaxed);
            dispatch_x_or_y("mouseup 3", &["click", "0x81"]);
        }
        "MDOWN" => {
            BTN3_DOWN.store(true, Ordering::Relaxed);
            dispatch_x_or_y("mousedown 2", &["click", "0x42"]);
        }
        "MUP" => {
            BTN3_DOWN.store(false, Ordering::Relaxed);
            dispatch_x_or_y("mouseup 2", &["click", "0x82"]);
        }
        "X1DOWN" => {
            BTN4_DOWN.store(true, Ordering::Relaxed);
            let _ = try_xdotool_pipe("mousedown 8");
        }
        "X1UP" => {
            BTN4_DOWN.store(false, Ordering::Relaxed);
            let _ = try_xdotool_pipe("mouseup 8");
        }
        "X2DOWN" => {
            BTN5_DOWN.store(true, Ordering::Relaxed);
            let _ = try_xdotool_pipe("mousedown 9");
        }
        "X2UP" => {
            BTN5_DOWN.store(false, Ordering::Relaxed);
            let _ = try_xdotool_pipe("mouseup 9");
        }
        "WHEEL" if parts.len() >= 2 => {
            if let Ok(delta) = parts[1].parse::<i32>() {
                if delta != 0 {
                    let btn = if delta > 0 { "4" } else { "5" };
                    let yamt = if delta > 0 { "1" } else { "-1" };
                    dispatch_x_or_y(
                        &format!("click {}", btn),
                        &["mousemove", "-w", "--", "0", yamt],
                    );
                }
            }
        }
        "HWHEEL" if parts.len() >= 2 => {
            if let Ok(delta) = parts[1].parse::<i32>() {
                if delta != 0 {
                    let btn = if delta > 0 { "7" } else { "6" };
                    let _ = try_xdotool_pipe(&format!("click {}", btn));
                }
            }
        }
        _ => {}
    }
}

fn query_linux_screen_size() -> (i64, i64) {
    if let Ok(out) = Command::new("xdotool").args(["getdisplaygeometry"]).output() {
        let s = String::from_utf8_lossy(&out.stdout);
        let mut it = s.split_whitespace();
        if let (Some(w), Some(h)) = (
            it.next().and_then(|v| v.parse::<i64>().ok()),
            it.next().and_then(|v| v.parse::<i64>().ok()),
        ) {
            return (w.max(1), h.max(1));
        }
    }
    if let Ok(out) = Command::new("xrandr").arg("--current").output() {
        let s = String::from_utf8_lossy(&out.stdout);
        for line in s.lines() {
            if line.contains("current ") {
                if let Some(rest) = line.split("current ").nth(1) {
                    let nums: Vec<&str> = rest.split(',').next().unwrap_or("").split('x').collect();
                    if nums.len() == 2 {
                        if let (Ok(w), Ok(h)) = (nums[0].trim().parse::<i64>(), nums[1].trim().parse::<i64>()) {
                            return (w.max(1), h.max(1));
                        }
                    }
                }
            }
        }
    }
    if let Ok(out) = Command::new("wlr-randr").output() {
        let s = String::from_utf8_lossy(&out.stdout);
        for line in s.lines() {
            if line.contains("(current)") {
                if let Some(res) = line.split_whitespace().next() {
                    let parts: Vec<&str> = res.split('x').collect();
                    if parts.len() == 2 {
                        if let (Ok(w), Ok(h)) = (parts[0].parse::<i64>(), parts[1].parse::<i64>()) {
                            return (w.max(1), h.max(1));
                        }
                    }
                }
            }
        }
    }
    (1920, 1080)
}

fn get_linux_screen_size() -> (i64, i64) {
    let lock = SCREEN_CACHE.get_or_init(|| {
        Mutex::new((
            Instant::now() - Duration::from_secs(60),
            (1920_i64, 1080_i64),
        ))
    });
    if let Ok(mut g) = lock.lock() {
        if g.0.elapsed() >= Duration::from_secs(5) {
            g.1 = query_linux_screen_size();
            g.0 = Instant::now();
        }
        return g.1;
    }
    (1920, 1080)
}

pub fn run() {
    let initial = load_config();
    let listen_port = initial.kvm_listen_port();
    let kvm_enabled = initial.modules.device_switcher.enabled;
    let pairing_key = initial.modules.device_switcher.pairing_key.clone();
    let allowed = initial.kvm_allowed_peers();

    let cfg = Arc::new(RwLock::new(initial));
    let kvm = Arc::new(KVMManager::new(
        if listen_port == 0 {
            KVM_DEFAULT_PORT
        } else {
            listen_port
        },
        None,
    ));
    kvm.sync_server(kvm_enabled, listen_port, pairing_key, allowed);

    unix_gui::run_unix_gui(cfg, Arc::clone(&kvm));
    kvm.stop();
}
