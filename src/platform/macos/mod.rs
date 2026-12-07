//! macOS Native Platform Backend (CoreGraphics CGEvent injection + LaunchAgent + Sequoia UI)

use crate::config::load_config;
use crate::network_kvm::{KVMManager, KVM_DEFAULT_PORT};
use crate::platform::unix_gui;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};

#[repr(C)]
#[derive(Copy, Clone)]
struct CGPoint {
    x: f64,
    y: f64,
}

#[repr(C)]
#[derive(Copy, Clone)]
struct CGSize {
    width: f64,
    height: f64,
}

#[repr(C)]
#[derive(Copy, Clone)]
struct CGRect {
    origin: CGPoint,
    size: CGSize,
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
    fn CGMainDisplayID() -> u32;
    fn CGDisplayBounds(display: u32) -> CGRect;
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
const K_CG_EVENT_LEFT_MOUSE_DRAGGED: u32 = 6;
const K_CG_EVENT_RIGHT_MOUSE_DRAGGED: u32 = 7;
const K_CG_EVENT_OTHER_MOUSE_DOWN: u32 = 25;
const K_CG_EVENT_OTHER_MOUSE_UP: u32 = 26;
const K_CG_EVENT_OTHER_MOUSE_DRAGGED: u32 = 27;
const K_CG_MOUSE_BUTTON_LEFT: u32 = 0;
const K_CG_MOUSE_BUTTON_RIGHT: u32 = 1;
const K_CG_MOUSE_BUTTON_CENTER: u32 = 2;
const K_CG_SCROLL_EVENT_UNIT_PIXEL: u32 = 0;

static LEFT_DOWN: AtomicBool = AtomicBool::new(false);
static RIGHT_DOWN: AtomicBool = AtomicBool::new(false);
static MIDDLE_DOWN: AtomicBool = AtomicBool::new(false);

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
            "NMOVE" if parts.len() >= 3 => {
                if let (Ok(nx), Ok(ny)) = (parts[1].parse::<i32>(), parts[2].parse::<i32>()) {
                    let b = CGDisplayBounds(CGMainDisplayID());
                    let x = b.origin.x + ((nx.clamp(0, 10000) as f64) / 10000.0) * (b.size.width - 1.0).max(1.0);
                    let y = b.origin.y + ((ny.clamp(0, 10000) as f64) / 10000.0) * (b.size.height - 1.0).max(1.0);
                    let pt = CGPoint { x, y };
                    let (ev_type, btn) = if LEFT_DOWN.load(Ordering::Relaxed) {
                        (K_CG_EVENT_LEFT_MOUSE_DRAGGED, K_CG_MOUSE_BUTTON_LEFT)
                    } else if RIGHT_DOWN.load(Ordering::Relaxed) {
                        (K_CG_EVENT_RIGHT_MOUSE_DRAGGED, K_CG_MOUSE_BUTTON_RIGHT)
                    } else if MIDDLE_DOWN.load(Ordering::Relaxed) {
                        (K_CG_EVENT_OTHER_MOUSE_DRAGGED, K_CG_MOUSE_BUTTON_CENTER)
                    } else {
                        (K_CG_EVENT_MOUSE_MOVED, K_CG_MOUSE_BUTTON_LEFT)
                    };
                    CGWarpMouseCursorPosition(pt);
                    let ev = CGEventCreateMouseEvent(std::ptr::null(), ev_type, pt, btn);
                    if !ev.is_null() {
                        CGEventPost(K_CG_HID_EVENT_TAP, ev);
                        CFRelease(ev);
                    }
                }
            }
            "MOVE" if parts.len() >= 3 => {
                if let (Ok(x), Ok(y)) = (parts[1].parse::<f64>(), parts[2].parse::<f64>()) {
                    if x.is_finite() && y.is_finite() {
                        let pt = CGPoint { x, y };
                        let (ev_type, btn) = if LEFT_DOWN.load(Ordering::Relaxed) {
                            (K_CG_EVENT_LEFT_MOUSE_DRAGGED, K_CG_MOUSE_BUTTON_LEFT)
                        } else if RIGHT_DOWN.load(Ordering::Relaxed) {
                            (K_CG_EVENT_RIGHT_MOUSE_DRAGGED, K_CG_MOUSE_BUTTON_RIGHT)
                        } else if MIDDLE_DOWN.load(Ordering::Relaxed) {
                            (K_CG_EVENT_OTHER_MOUSE_DRAGGED, K_CG_MOUSE_BUTTON_CENTER)
                        } else {
                            (K_CG_EVENT_MOUSE_MOVED, K_CG_MOUSE_BUTTON_LEFT)
                        };
                        CGWarpMouseCursorPosition(pt);
                        let ev = CGEventCreateMouseEvent(std::ptr::null(), ev_type, pt, btn);
                        if !ev.is_null() {
                            CGEventPost(K_CG_HID_EVENT_TAP, ev);
                            CFRelease(ev);
                        }
                    }
                }
            }
            "LDOWN" => {
                LEFT_DOWN.store(true, Ordering::Relaxed);
                post_mouse_button(K_CG_EVENT_LEFT_MOUSE_DOWN, K_CG_MOUSE_BUTTON_LEFT);
            }
            "LUP" => {
                LEFT_DOWN.store(false, Ordering::Relaxed);
                post_mouse_button(K_CG_EVENT_LEFT_MOUSE_UP, K_CG_MOUSE_BUTTON_LEFT);
            }
            "RDOWN" => {
                RIGHT_DOWN.store(true, Ordering::Relaxed);
                post_mouse_button(K_CG_EVENT_RIGHT_MOUSE_DOWN, K_CG_MOUSE_BUTTON_RIGHT);
            }
            "RUP" => {
                RIGHT_DOWN.store(false, Ordering::Relaxed);
                post_mouse_button(K_CG_EVENT_RIGHT_MOUSE_UP, K_CG_MOUSE_BUTTON_RIGHT);
            }
            "MDOWN" => {
                MIDDLE_DOWN.store(true, Ordering::Relaxed);
                post_mouse_button(K_CG_EVENT_OTHER_MOUSE_DOWN, K_CG_MOUSE_BUTTON_CENTER);
            }
            "MUP" => {
                MIDDLE_DOWN.store(false, Ordering::Relaxed);
                post_mouse_button(K_CG_EVENT_OTHER_MOUSE_UP, K_CG_MOUSE_BUTTON_CENTER);
            }
            "WHEEL" if parts.len() >= 2 => {
                if let Ok(delta) = parts[1].parse::<i32>() {
                    if delta != 0 {
                        let px = (delta / 4).clamp(-60, 60);
                        let px = if px == 0 { delta.signum() } else { px };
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
            }
            "HWHEEL" if parts.len() >= 2 => {
                if let Ok(delta) = parts[1].parse::<i32>() {
                    if delta != 0 {
                        let px = (delta / 4).clamp(-60, 60);
                        let px = if px == 0 { delta.signum() } else { px };
                        let ev = CGEventCreateScrollWheelEvent2(
                            std::ptr::null(),
                            K_CG_SCROLL_EVENT_UNIT_PIXEL,
                            2,
                            0,
                            -px,
                            0,
                        );
                        if !ev.is_null() {
                            CGEventPost(K_CG_HID_EVENT_TAP, ev);
                            CFRelease(ev);
                        }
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

    unix_gui::run_unix_gui(cfg, Arc::clone(&kvm));
    kvm.stop();
}
