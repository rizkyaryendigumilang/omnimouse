#![cfg_attr(windows, windows_subsystem = "windows")]

//! OmniMouse Studio — 100% Native Rust Cross-Platform Mouse & KVM Engine
//! - Windows (`platform::windows`): Pure Win32 + GDI+ UI (~600 KB, ~1 MB RAM) + WH_MOUSE_LL Hook + Tray + OSD
//! - macOS   (`platform::macos`)  : Native Sequoia Dark UI + CoreGraphics KVM Injection + LaunchAgent
//! - Linux   (`platform::linux`)  : Native Sequoia Dark UI + X11/Wayland KVM Injection + XDG Autostart

mod core;
mod platform;

pub use core::config;
pub use core::network_kvm;

fn main() {
    platform::current::run();
}
