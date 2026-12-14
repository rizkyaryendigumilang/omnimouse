//! macOS Native Platform Backend (CoreGraphics CGEvent injection + LaunchAgent + Sequoia UI)

use crate::config::load_config;
use crate::network_kvm::{scale_norm_coord, KVMManager, KVM_DEFAULT_PORT};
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
    fn CGGetActiveDisplayList(max_displays: u32, active_displays: *mut u32, display_count: *mut u32) -> i32;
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
static X1_DOWN: AtomicBool = AtomicBool::new(false);
static X2_DOWN: AtomicBool = AtomicBool::new(false);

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

unsafe fn virtual_display_bounds() -> CGRect {
    let mut ids = [0u32; 16];
    let mut count = 0u32;
    if CGGetActiveDisplayList(ids.len() as u32, ids.as_mut_ptr(), &mut count) == 0 && count > 0 {
        let mut min_x = f64::INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        for &id in &ids[..(count as usize).min(ids.len())] {
            let b = CGDisplayBounds(id);
            min_x = min_x.min(b.origin.x);
            min_y = min_y.min(b.origin.y);
            max_x = max_x.max(b.origin.x + b.size.width);
            max_y = max_y.max(b.origin.y + b.size.height);
        }
        if min_x.is_finite() && max_x > min_x && max_y > min_y {
            return CGRect {
                origin: CGPoint { x: min_x, y: min_y },
                size: CGSize {
                    width: max_x - min_x,
                    height: max_y - min_y,
                },
            };
        }
    }
    CGDisplayBounds(CGMainDisplayID())
}

/// Releases any held mouse buttons when a KVM TCP client disconnects unexpectedly.
pub fn on_kvm_client_disconnect() {
    unsafe {
        if LEFT_DOWN.swap(false, Ordering::SeqCst) {
            post_mouse_button(K_CG_EVENT_LEFT_MOUSE_UP, K_CG_MOUSE_BUTTON_LEFT);
        }
        if RIGHT_DOWN.swap(false, Ordering::SeqCst) {
            post_mouse_button(K_CG_EVENT_RIGHT_MOUSE_UP, K_CG_MOUSE_BUTTON_RIGHT);
        }
        if MIDDLE_DOWN.swap(false, Ordering::SeqCst) {
            post_mouse_button(K_CG_EVENT_OTHER_MOUSE_UP, K_CG_MOUSE_BUTTON_CENTER);
        }
        if X1_DOWN.swap(false, Ordering::SeqCst) {
            post_mouse_button(K_CG_EVENT_OTHER_MOUSE_UP, 3);
        }
        if X2_DOWN.swap(false, Ordering::SeqCst) {
            post_mouse_button(K_CG_EVENT_OTHER_MOUSE_UP, 4);
        }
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
                    let b = virtual_display_bounds();
                    let x = scale_norm_coord(nx, b.origin.x.round() as i64, b.size.width.round() as i64) as f64;
                    let y = scale_norm_coord(ny, b.origin.y.round() as i64, b.size.height.round() as i64) as f64;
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
            "X1DOWN" => {
                X1_DOWN.store(true, Ordering::Relaxed);
                post_mouse_button(K_CG_EVENT_OTHER_MOUSE_DOWN, 3);
            }
            "X1UP" => {
                X1_DOWN.store(false, Ordering::Relaxed);
                post_mouse_button(K_CG_EVENT_OTHER_MOUSE_UP, 3);
            }
            "X2DOWN" => {
                X2_DOWN.store(true, Ordering::Relaxed);
                post_mouse_button(K_CG_EVENT_OTHER_MOUSE_DOWN, 4);
            }
            "X2UP" => {
                X2_DOWN.store(false, Ordering::Relaxed);
                post_mouse_button(K_CG_EVENT_OTHER_MOUSE_UP, 4);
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
