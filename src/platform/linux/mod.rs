//! Linux Native Platform Backend (X11/Wayland KVM Input Dispatch + XDG + Sequoia UI)

use crate::config::load_config;
use crate::network_kvm::{KVMManager, KVM_DEFAULT_PORT};
use crate::platform::unix_gui;
use std::process::Command;
use std::sync::{Arc, RwLock};

fn run_xdotool(args: &[&str]) -> bool {
    Command::new("xdotool")
        .args(args)
        .status()
        .is_ok_and(|s| s.success())
}

fn run_ydotool(args: &[&str]) -> bool {
    Command::new("ydotool")
        .args(args)
        .status()
        .is_ok_and(|s| s.success())
}

fn dispatch_x_or_y(xdo: &[&str], ydo: &[&str]) {
    if !run_xdotool(xdo) {
        let _ = run_ydotool(ydo);
    }
}

/// Injects incoming remote KVM mouse events on Linux (xdotool on X11/XWayland, ydotool fallback).
pub fn inject_remote_input(parts: &[&str]) {
    if parts.is_empty() {
        return;
    }
    match parts[0] {
        "NMOVE" if parts.len() >= 3 => {
            if let (Ok(nx), Ok(ny)) = (parts[1].parse::<i32>(), parts[2].parse::<i32>()) {
                let (w, h) = get_linux_screen_size();
                let sx = ((nx.clamp(0, 10000) as i64 * (w - 1).max(1)) / 10000).to_string();
                let sy = ((ny.clamp(0, 10000) as i64 * (h - 1).max(1)) / 10000).to_string();
                dispatch_x_or_y(
                    &["mousemove", "--", &sx, &sy],
                    &["mousemove", "--absolute", "-x", &sx, "-y", &sy],
                );
            }
        }
        "MOVE" if parts.len() >= 3 => {
            if let (Ok(x), Ok(y)) = (parts[1].parse::<i32>(), parts[2].parse::<i32>()) {
                let sx = x.to_string();
                let sy = y.to_string();
                dispatch_x_or_y(
                    &["mousemove", "--", &sx, &sy],
                    &["mousemove", "--absolute", "-x", &sx, "-y", &sy],
                );
            }
        }
        "LDOWN" => dispatch_x_or_y(&["mousedown", "1"], &["click", "0x40"]),
        "LUP" => dispatch_x_or_y(&["mouseup", "1"], &["click", "0x80"]),
        "RDOWN" => dispatch_x_or_y(&["mousedown", "3"], &["click", "0x41"]),
        "RUP" => dispatch_x_or_y(&["mouseup", "3"], &["click", "0x81"]),
        "MDOWN" => dispatch_x_or_y(&["mousedown", "2"], &["click", "0x42"]),
        "MUP" => dispatch_x_or_y(&["mouseup", "2"], &["click", "0x82"]),
        "WHEEL" if parts.len() >= 2 => {
            if let Ok(delta) = parts[1].parse::<i32>() {
                if delta != 0 {
                    let btn = if delta > 0 { "4" } else { "5" };
                    let yamt = if delta > 0 { "1" } else { "-1" };
                    dispatch_x_or_y(&["click", btn], &["mousemove", "-w", "--", "0", yamt]);
                }
            }
        }
        "HWHEEL" if parts.len() >= 2 => {
            if let Ok(delta) = parts[1].parse::<i32>() {
                if delta != 0 {
                    let btn = if delta > 0 { "7" } else { "6" };
                    let _ = run_xdotool(&["click", btn]);
                }
            }
        }
        _ => {}
    }
}

fn get_linux_screen_size() -> (i64, i64) {
    if let Ok(out) = Command::new("xdotool").args(["getdisplaygeometry"]).output() {
        let s = String::from_utf8_lossy(&out.stdout);
        let mut it = s.split_whitespace();
        if let (Some(w), Some(h)) = (it.next().and_then(|v| v.parse::<i64>().ok()), it.next().and_then(|v| v.parse::<i64>().ok())) {
            return (w.max(1), h.max(1));
        }
    }
    (1920, 1080)
}

pub fn run() {
    let cfg = Arc::new(RwLock::new(load_config()));
    let kvm = Arc::new(KVMManager::new(KVM_DEFAULT_PORT, None));
    kvm.start_server();

    unix_gui::run_unix_gui(cfg, Arc::clone(&kvm));
    kvm.stop();
}
