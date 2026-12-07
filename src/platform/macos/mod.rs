//! macOS Native Platform Backend (CoreGraphics CGEvent injection + LaunchAgent + Sequoia UI)

use crate::config::load_config;
use crate::network_kvm::{KVMManager, KVM_DEFAULT_PORT};
use crate::platform::unix_gui;
use std::ffi::c_void;
use std::sync::{Arc, RwLock};

#[repr(C)]
#[derive(Copy, Clone)]
struct CGPoint {
    x: f64,
    y: f64,
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGEventCreateMouseEvent(
        source: *const c_void,
        mouse_type: u32,
        mouse_cursor_position: CGPoint,
        mouse_button: u32,
    ) -> *mut c_void;
    fn CGEventCreateScrollWheelEvent2(
        source: *const c_void,
        units: u32,
        wheel_count: u32,
        wheel1: i32,
        wheel2: i32,
        wheel3: i32,
    ) -> *mut c_void;
    fn CGEventPost(tap: u32, event: *mut c_void);
    fn CGWarpMouseCursorPosition(new_cursor_position: CGPoint) -> i32;
    fn CGEventCreate(source: *const c_void) -> *mut c_void;
    fn CGEventGetLocation(event: *const c_void) -> CGPoint;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRelease(cf: *const c_void);
}

const K_CG_HID_EVENT_TAP: u32 = 0;
const K_CG_EVENT_LEFT_MOUSE_DOWN: u32 = 1;
const K_CG_EVENT_LEFT_MOUSE_UP: u32 = 2;
const K_CG_EVENT_RIGHT_MOUSE_DOWN: u32 = 3;
const K_CG_EVENT_RIGHT_MOUSE_UP: u32 = 4;
const K_CG_EVENT_MOUSE_MOVED: u32 = 5;
const K_CG_EVENT_OTHER_MOUSE_DOWN: u32 = 25;
const K_CG_EVENT_OTHER_MOUSE_UP: u32 = 26;
const K_CG_MOUSE_BUTTON_LEFT: u32 = 0;
const K_CG_MOUSE_BUTTON_RIGHT: u32 = 1;
const K_CG_MOUSE_BUTTON_CENTER: u32 = 2;
const K_CG_SCROLL_EVENT_UNIT_PIXEL: u32 = 0;

unsafe fn current_cursor_pos() -> CGPoint {
    let ev = CGEventCreate(std::ptr::null());
    if ev.is_null() {
        return CGPoint { x: 0.0, y: 0.0 };
    }
    let pt = CGEventGetLocation(ev);
    CFRelease(ev);
    pt
}

unsafe fn post_mouse_button(event_type: u32, button: u32) {
    let pos = current_cursor_pos();
    let ev = CGEventCreateMouseEvent(std::ptr::null(), event_type, pos, button);
    if !ev.is_null() {
        CGEventPost(K_CG_HID_EVENT_TAP, ev);
        CFRelease(ev);
    }
}

/// Injects incoming remote KVM mouse events natively via macOS CoreGraphics.
pub fn inject_remote_input(parts: &[&str]) {
    if parts.is_empty() {
        return;
    }
    unsafe {
        match parts[0] {
            "MOVE" if parts.len() >= 3 => {
                if let (Ok(x), Ok(y)) = (parts[1].parse::<f64>(), parts[2].parse::<f64>()) {
                    let pt = CGPoint { x, y };
                    CGWarpMouseCursorPosition(pt);
                    let ev = CGEventCreateMouseEvent(
                        std::ptr::null(),
                        K_CG_EVENT_MOUSE_MOVED,
                        pt,
                        K_CG_MOUSE_BUTTON_LEFT,
                    );
                    if !ev.is_null() {
                        CGEventPost(K_CG_HID_EVENT_TAP, ev);
                        CFRelease(ev);
                    }
                }
            }
            "LDOWN" => post_mouse_button(K_CG_EVENT_LEFT_MOUSE_DOWN, K_CG_MOUSE_BUTTON_LEFT),
            "LUP" => post_mouse_button(K_CG_EVENT_LEFT_MOUSE_UP, K_CG_MOUSE_BUTTON_LEFT),
            "RDOWN" => post_mouse_button(K_CG_EVENT_RIGHT_MOUSE_DOWN, K_CG_MOUSE_BUTTON_RIGHT),
            "RUP" => post_mouse_button(K_CG_EVENT_RIGHT_MOUSE_UP, K_CG_MOUSE_BUTTON_RIGHT),
            "MDOWN" => post_mouse_button(K_CG_EVENT_OTHER_MOUSE_DOWN, K_CG_MOUSE_BUTTON_CENTER),
            "MUP" => post_mouse_button(K_CG_EVENT_OTHER_MOUSE_UP, K_CG_MOUSE_BUTTON_CENTER),
            "WHEEL" if parts.len() >= 2 => {
                if let Ok(delta) = parts[1].parse::<i32>() {
                    let px = (delta / 10).clamp(-60, 60);
                    let ev = CGEventCreateScrollWheelEvent2(
                        std::ptr::null(),
                        K_CG_SCROLL_EVENT_UNIT_PIXEL,
                        1,
                        px,
                        0,
                        0,
                    );
                    if !ev.is_null() {
                        CGEventPost(K_CG_HID_EVENT_TAP, ev);
                        CFRelease(ev);
                    }
                }
            }
            _ => {}
        }
    }
}

pub fn run() {
    let cfg = Arc::new(RwLock::new(load_config()));
    let kvm = Arc::new(KVMManager::new(KVM_DEFAULT_PORT, None));
    kvm.start_server();

    unix_gui::run_unix_gui(cfg, kvm);
}
