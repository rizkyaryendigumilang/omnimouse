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

/// Injects incoming remote KVM mouse events on Linux (xdotool on X11/XWayland, ydotool fallback).
pub fn inject_remote_input(parts: &[&str]) {
    if parts.is_empty() {
        return;
    }
    match parts[0] {
        "MOVE" if parts.len() >= 3 => {
            if let (Ok(x), Ok(y)) = (parts[1].parse::<i32>(), parts[2].parse::<i32>()) {
                let sx = x.to_string();
                let sy = y.to_string();
                if !run_xdotool(&["mousemove", &sx, &sy]) {
                    let _ = Command::new("ydotool")
                        .args(["mousemove", "--absolute", "-x", &sx, "-y", &sy])
                        .status();
                }
            }
        }
        "LDOWN" => {
            let _ = run_xdotool(&["mousedown", "1"]);
        }
        "LUP" => {
            let _ = run_xdotool(&["mouseup", "1"]);
        }
        "RDOWN" => {
            let _ = run_xdotool(&["mousedown", "3"]);
        }
        "RUP" => {
            let _ = run_xdotool(&["mouseup", "3"]);
        }
        "MDOWN" => {
            let _ = run_xdotool(&["mousedown", "2"]);
        }
        "MUP" => {
            let _ = run_xdotool(&["mouseup", "2"]);
        }
        "WHEEL" if parts.len() >= 2 => {
            if let Ok(delta) = parts[1].parse::<i32>() {
                let _ = run_xdotool(&["click", if delta > 0 { "4" } else { "5" }]);
            }
        }
        _ => {}
    }
}

pub fn run() {
    let cfg = Arc::new(RwLock::new(load_config()));
    let kvm = Arc::new(KVMManager::new(KVM_DEFAULT_PORT, None));
    kvm.start_server();

    unix_gui::run_unix_gui(cfg, kvm);
}
