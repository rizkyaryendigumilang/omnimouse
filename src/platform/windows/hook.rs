//! OmniMouse - Complete Flagship Windows Low-Level Mouse Hook Engine (100% Native Rust)
//! Implements all 10 Pillars with 0ms input latency and ultra-low memory footprint:
//! 1. XMBC Profile-Aware Remap with 30+ Actions & Dual-Action Hold vs Tap
//! 2. Kinetic Smooth Scroll with Inertia Physics & MagSpeed Free-Spin
//! 3. 3-Device Screen Switcher (KVM Network Socket & OSD)
//! 4. Anywhere Window Drag (Alt+LeftClick) & Anywhere Resize (Alt+RightClick)
//! 5. 360° Drag Canvas Pan (Button 4 Drag for Figma & Excel)
//! 6. Universal Meeting Mic Mute (Shift+MiddleClick)
//! 7. Multi-Monitor Cursor Teleport (Ctrl+MiddleClick)
//! 8. Logi AI Action Ring (Double-click Button 5)
//! 9. Presentation Spotlight & Shake-to-Find
//! 10. Title-Bar Middle-Click Always-on-Top & Taskbar Hover Volume

use crate::config::{compress_process_memory, is_active_action, AppConfig, Profile};
use crate::network_kvm::{KVMManager, KVM_DEFAULT_PORT};
use super::osd::OSDManager;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock, RwLock};
use std::thread;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{BOOL, CloseHandle, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};
use windows_sys::Win32::System::Threading::{
    GetCurrentThreadId, OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    keybd_event, mouse_event, GetAsyncKeyState, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP,
    MOUSEEVENTF_HWHEEL, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_WHEEL,
    MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, VK_CONTROL, VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE,
    VK_MEDIA_PREV_TRACK, VK_MENU, VK_SHIFT, VK_VOLUME_DOWN, VK_VOLUME_MUTE, VK_VOLUME_UP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetAncestor, GetClassNameW, GetForegroundWindow, GetMessageW,
    GetSystemMetrics, GetWindowLongW, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId,
    PostThreadMessageW, SendMessageTimeoutW, SetCursorPos, SetWindowPos, SetWindowsHookExW,
    ShowWindow, TranslateMessage, UnhookWindowsHookEx, WindowFromPoint, GA_ROOT, GWL_EXSTYLE,
    HHOOK, HTCAPTION, HWND_NOTOPMOST, HWND_TOPMOST, MSG, MSLLHOOKSTRUCT, SMTO_ABORTIFHUNG,
    SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SWP_ASYNCWINDOWPOS,
    SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_RESTORE, WH_MOUSE_LL, WM_APPCOMMAND, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEHWHEEL, WM_MOUSEMOVE, WM_MOUSEWHEEL,
    WM_NCHITTEST, WM_QUIT, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_XBUTTONDOWN, WM_XBUTTONUP,
    WS_EX_TOPMOST, WS_MAXIMIZE, GWL_STYLE,
};

const XBUTTON1_ID: u16 = 0x0001;
const XBUTTON2_ID: u16 = 0x0002;
const HWND_BROADCAST_PTR: HWND = 0xFFFF as HWND;

pub type ProfileChangeFn = Arc<dyn Fn(Profile, String) + Send + Sync>;

// =========================================================================
// KINETIC SMOOTH SCROLL ENGINE (~110 FPS)
// =========================================================================
pub struct KineticScrollEngine {
    state: Arc<Mutex<KineticState>>,
    wake: Arc<Condvar>,
    running: Arc<AtomicBool>,
}

struct KineticState {
    momentum: f64,
    friction: f64,
    last_tick: Instant,
}

impl KineticScrollEngine {
    pub fn new() -> Self {
        let state = Arc::new(Mutex::new(KineticState {
            momentum: 0.0,
            friction: 0.88,
            last_tick: Instant::now() - Duration::from_secs(5),
        }));
        let wake = Arc::new(Condvar::new());
        let running = Arc::new(AtomicBool::new(true));

        let st_clone = Arc::clone(&state);
        let wake_clone = Arc::clone(&wake);
        let run_clone = Arc::clone(&running);
        thread::spawn(move || {
            let mut guard = match st_clone.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            while run_clone.load(Ordering::Relaxed) {
                while run_clone.load(Ordering::Relaxed) && guard.momentum.abs() <= 3.0 {
                    guard.momentum = 0.0;
                    guard = match wake_clone.wait(guard) {
                        Ok(g) => g,
                        Err(_) => return,
                    };
                }
                if !run_clone.load(Ordering::Relaxed) {
                    break;
                }
                let mut step = (guard.momentum * 0.18) as i32;
                if step == 0 {
                    step = if guard.momentum > 0.0 { 1 } else { -1 };
                }
                let decay = guard.friction.clamp(0.70, 0.96);
                guard.momentum *= decay;
                if guard.momentum.abs() <= 3.0 {
                    guard.momentum = 0.0;
                }
                drop(guard);
                if step != 0 {
                    unsafe {
                        mouse_event(MOUSEEVENTF_WHEEL, 0, 0, step, 0);
                    }
                }
                thread::sleep(Duration::from_millis(9)); // ~110 FPS only while gliding
                guard = match st_clone.lock() {
                    Ok(g) => g,
                    Err(_) => return,
                };
            }
        });

        Self { state, wake, running }
    }

    pub fn add_delta(&self, raw_delta: i32, free_spin: bool, friction: f64) {
        if let Ok(mut s) = self.state.lock() {
            let now = Instant::now();
            let dt = now.duration_since(s.last_tick).as_secs_f64();
            s.last_tick = now;
            s.friction = friction.clamp(0.70, 0.96);

            let boost = if free_spin && dt < 0.045 { 2.4 } else { 1.0 };

            if (raw_delta > 0 && s.momentum < 0.0) || (raw_delta < 0 && s.momentum > 0.0) {
                s.momentum = 0.0;
            }
            s.momentum += (raw_delta as f64) * boost;
            self.wake.notify_one();
        }
    }

    pub fn clear(&self) {
        if let Ok(mut s) = self.state.lock() {
            s.momentum = 0.0;
        }
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
        self.clear();
        self.wake.notify_all();
    }

    #[cfg(test)]
    pub fn current_momentum(&self) -> f64 {
        self.state.lock().map(|s| s.momentum).unwrap_or(0.0)
    }
}

// =========================================================================
// KEYSTROKE PARSER & EXECUTOR
// =========================================================================
const SPECIAL_ACTION_VKS: &[(&str, u8)] = &[
    ("Volume Up", VK_VOLUME_UP as u8),
    ("Volume Down", VK_VOLUME_DOWN as u8),
    ("Mute Audio", VK_VOLUME_MUTE as u8),
    ("Play / Pause", VK_MEDIA_PLAY_PAUSE as u8),
    ("Next Track", VK_MEDIA_NEXT_TRACK as u8),
    ("Prev Track", VK_MEDIA_PREV_TRACK as u8),
];

const KEY_NAME_VKS: &[(&str, u8)] = &[
    ("ctrl", 0x11),
    ("control", 0x11),
    ("shift", 0x10),
    ("alt", 0x12),
    ("win", 0x5B),
    ("super", 0x5B),
    ("cmd", 0x5B),
    ("enter", 0x0D),
    ("return", 0x0D),
    ("space", 0x20),
    ("esc", 0x1B),
    ("escape", 0x1B),
    ("backspace", 0x08),
    ("tab", 0x09),
    ("del", 0x2E),
    ("delete", 0x2E),
    ("ins", 0x2D),
    ("insert", 0x2D),
    ("home", 0x24),
    ("end", 0x23),
    ("pgup", 0x21),
    ("pageup", 0x21),
    ("pgdn", 0x22),
    ("pagedown", 0x22),
    ("up", 0x26),
    ("down", 0x28),
    ("left", 0x25),
    ("right", 0x27),
    ("`", 0xC0),
    ("capslock", 0x14),
    ("printscreen", 0x2C),
    ("prtsc", 0x2C),
    ("pause", 0x13),
    ("-", 0xBD),
    ("minus", 0xBD),
    ("=", 0xBB),
    ("equals", 0xBB),
    ("plus", 0xBB),
    ("[", 0xDB),
    ("]", 0xDD),
    ("\\", 0xDC),
    (";", 0xBA),
    ("'", 0xDE),
    (",", 0xBC),
    (".", 0xBE),
    ("/", 0xBF),
];

#[inline]
const fn is_extended_vk(vk: u8) -> bool {
    matches!(vk, 0x21..=0x28 | 0x2C | 0x2D | 0x2E | 0x5B)
}

pub fn parse_action_vks(action_str: &str) -> Vec<u8> {
    if !is_active_action(action_str) {
        return Vec::new();
    }
    if let Some(&(_, vk)) = SPECIAL_ACTION_VKS.iter().find(|&&(pat, _)| action_str.contains(pat)) {
        return vec![vk];
    }

    let combo = match (action_str.rfind('('), action_str.rfind(')')) {
        (Some(l), Some(r)) if r > l => &action_str[l + 1..r],
        _ => action_str,
    };

    // Split on '+' while preserving literal trailing '+' (e.g. "Ctrl++")
    let mut parts: Vec<&str> = Vec::new();
    let bytes = combo.as_bytes();
    let mut start = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'+' {
            let tok = combo[start..i].trim();
            if !tok.is_empty() {
                parts.push(tok);
                start = i + 1;
            } else if i + 1 == bytes.len() {
                parts.push("+");
                start = i + 1;
            }
        }
        i += 1;
    }
    if start < combo.len() {
        let tail = combo[start..].trim();
        if !tail.is_empty() {
            parts.push(tail);
        }
    }

    parts
        .into_iter()
        .filter_map(|raw| {
            let p = raw.to_lowercase();
            if p == "+" {
                return Some(0xBB);
            }
            if let Some(&(_, vk)) = KEY_NAME_VKS.iter().find(|&&(k, _)| k == p) {
                return Some(vk);
            }
            if let Some(n) = p.strip_prefix('f').and_then(|s| s.parse::<u8>().ok()) {
                if (1..=24).contains(&n) {
                    return Some(0x6F + n);
                }
            }
            let mut chars = p.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) if c.is_ascii_alphabetic() => Some(c.to_ascii_uppercase() as u8),
                (Some(c), None) if c.is_ascii_digit() => Some(c as u8),
                _ => None,
            }
        })
        .collect()
}

pub fn execute_action_async(action_str: &str) -> bool {
    let vks = parse_action_vks(action_str);
    if vks.is_empty() {
        return false;
    }
    thread::spawn(move || unsafe {
        for &vk in &vks {
            let ext = if is_extended_vk(vk) {
                KEYEVENTF_EXTENDEDKEY
            } else {
                0
            };
            keybd_event(vk, 0, ext, 0);
            if vks.len() > 1 {
                thread::sleep(Duration::from_millis(10));
            }
        }
        if vks.len() > 1 {
            thread::sleep(Duration::from_millis(20));
        }
        for &vk in vks.iter().rev() {
            let ext = if is_extended_vk(vk) {
                KEYEVENTF_EXTENDEDKEY
            } else {
                0
            };
            keybd_event(vk, 0, KEYEVENTF_KEYUP | ext, 0);
        }
    });
    true
}

#[inline]
fn is_vk_down(vk: u16) -> bool {
    unsafe { (GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0 }
}

#[inline]
const fn wheel_delta(info: &MSLLHOOKSTRUCT) -> i16 {
    ((info.mouseData >> 16) as u16) as i16
}

fn is_taskbar_class(name: &str) -> bool {
    matches!(name, "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
}

fn is_shell_window_class(name: &str) -> bool {
    is_taskbar_class(name) || matches!(name, "Progman" | "WorkerW")
}

fn is_point_on_taskbar(pt: POINT) -> bool {
    unsafe {
        let hwnd_under = WindowFromPoint(pt);
        if hwnd_under.is_null() {
            return false;
        }
        let root = GetAncestor(hwnd_under, GA_ROOT);
        let target = if root.is_null() { hwnd_under } else { root };
        let mut cls_buf = [0u16; 64];
        let len = GetClassNameW(target, cls_buf.as_mut_ptr(), cls_buf.len() as i32) as usize;
        len > 0 && is_taskbar_class(&String::from_utf16_lossy(&cls_buf[..len]))
    }
}

fn is_point_on_caption(pt: POINT) -> bool {
    unsafe {
        let root_hwnd = GetAncestor(WindowFromPoint(pt), GA_ROOT);
        if root_hwnd.is_null() {
            return false;
        }
        let lparam = ((pt.y as isize) << 16) | ((pt.x as isize) & 0xFFFF);
        let mut hit: usize = 0;
        SendMessageTimeoutW(
            root_hwnd,
            WM_NCHITTEST,
            0,
            lparam,
            SMTO_ABORTIFHUNG,
            50,
            &mut hit,
        ) != 0
            && hit == HTCAPTION as usize
    }
}

fn root_window_rect(pt: POINT) -> Option<(HWND, RECT)> {
    unsafe {
        let hwnd = WindowFromPoint(pt);
        let root = GetAncestor(hwnd, GA_ROOT);
        if root.is_null() {
            return None;
        }
        let mut cls_buf = [0u16; 64];
        let len = GetClassNameW(root, cls_buf.as_mut_ptr(), cls_buf.len() as i32) as usize;
        if len > 0 && is_shell_window_class(&String::from_utf16_lossy(&cls_buf[..len])) {
            return None;
        }
        let mut rect: RECT = std::mem::zeroed();
        GetWindowRect(root, &mut rect);
        Some((root, rect))
    }
}

fn click_mouse_synthetic(down: u32, up: u32, data: i32) {
    unsafe {
        mouse_event(down, 0, 0, data, 0);
        mouse_event(up, 0, 0, data, 0);
    }
}

#[derive(Clone, Copy)]
struct HookFlags {
    bypassed: bool,
    notify_device_switch: bool,
    anywhere_drag: bool,
    anywhere_resize: bool,
    canvas_pan: bool,
    taskbar_vol: bool,
    vol_step: u32,
    mic_mute: bool,
    teleport: bool,
    dev_enabled: bool,
    dev_hold_ms: u64,
    dev_active_idx: usize,
    pin_enabled: bool,
    smooth_enabled: bool,
    smooth_reverse: bool,
    smooth_free_spin: bool,
    smooth_inertia: f64,
    smart_remap: bool,
    smart_hold_ms: u64,
    ai_ring: bool,
    shake_spotlight: bool,
}

impl HookFlags {
    fn from_config(bypassed: bool, c: &AppConfig) -> Self {
        let m = &c.modules;
        Self {
            bypassed,
            notify_device_switch: c.general.notify_on_device_switch,
            anywhere_drag: m.anywhere_window_drag.enabled,
            anywhere_resize: m.anywhere_window_drag.resize_enabled,
            canvas_pan: m.canvas_pan_360.enabled,
            taskbar_vol: m.taskbar_scroll_volume.enabled,
            vol_step: m.taskbar_scroll_volume.volume_step,
            mic_mute: m.universal_mic_mute.enabled,
            teleport: m.multi_monitor_teleport.enabled,
            dev_enabled: m.device_switcher.enabled,
            dev_hold_ms: m.device_switcher.hold_threshold_ms,
            dev_active_idx: m.device_switcher.active_device_index,
            pin_enabled: m.middle_click_pin_ontop.enabled,
            smooth_enabled: m.smooth_scroll.enabled,
            smooth_reverse: m.smooth_scroll.reverse_direction,
            smooth_free_spin: m.smooth_scroll.free_spin_simulation,
            smooth_inertia: m.smooth_scroll.inertia_factor,
            smart_remap: m.smart_remap.enabled,
            smart_hold_ms: m.smart_remap.hold_threshold_ms,
            ai_ring: m.ai_action_ring.enabled,
            shake_spotlight: m.shake_spotlight.enabled,
        }
    }
}

struct AltWinOp {
    is_resize: bool,
    hwnd: usize,
    start_pt: (i32, i32),
    orig_rect: RECT,
}

// =========================================================================
// MOUSE HOOK ENGINE
// =========================================================================
struct HookMutableState {
    cached_hwnd: usize,
    cached_hwnd_time: Instant,
    cached_proc_name: String,
    current_active_profile_name: String,
    current_proc_name: String,

    // Middle button hold / device switcher
    mbutton_down_time: Option<Instant>,
    mbutton_is_held: bool,
    mbutton_modifier_consumed: bool,
    mbutton_seq: u64,
    current_device_selection: usize,

    // Side buttons
    xbutton1_down_time: Option<Instant>,
    xbutton2_down_time: Option<Instant>,
    last_button5_up_time: Option<Instant>,
    button5_tap_seq: u64,

    // Window drag / resize (Alt+Left / Alt+Right)
    alt_win_op: Option<AltWinOp>,

    // 360 Canvas pan
    is_canvas_panning: bool,
    pan_start_pt: (i32, i32),

    // Mic mute state
    mic_is_muted: bool,

    // Remapped Left/Right button swallow tracking
    swallowed_lbutton: bool,
    swallowed_rbutton: bool,

    // Shake-to-find
    shake_initialized: bool,
    last_shake_pt: (i32, i32),
    shake_accum_dx: i32,
    last_shake_dir: i32,
    last_shake_time: Instant,
    shake_count: u32,
}

impl Default for HookMutableState {
    fn default() -> Self {
        Self {
            cached_hwnd: 0,
            cached_hwnd_time: Instant::now() - Duration::from_secs(10),
            cached_proc_name: String::new(),
            current_active_profile_name: "Default (Global)".into(),
            current_proc_name: String::new(),
            mbutton_down_time: None,
            mbutton_is_held: false,
            mbutton_modifier_consumed: false,
            mbutton_seq: 0,
            current_device_selection: 0,
            xbutton1_down_time: None,
            xbutton2_down_time: None,
            last_button5_up_time: None,
            button5_tap_seq: 0,
            alt_win_op: None,
            is_canvas_panning: false,
            pan_start_pt: (0, 0),
            mic_is_muted: false,
            swallowed_lbutton: false,
            swallowed_rbutton: false,
            shake_initialized: false,
            last_shake_pt: (0, 0),
            shake_accum_dx: 0,
            last_shake_dir: 0,
            last_shake_time: Instant::now(),
            shake_count: 0,
        }
    }
}

impl HookMutableState {
    fn clear_transient(&mut self) {
        self.mbutton_down_time = None;
        self.mbutton_is_held = false;
        self.mbutton_modifier_consumed = false;
        self.mbutton_seq = self.mbutton_seq.wrapping_add(1);
        self.xbutton1_down_time = None;
        self.xbutton2_down_time = None;
        self.button5_tap_seq = self.button5_tap_seq.wrapping_add(1);
        self.alt_win_op = None;
        self.is_canvas_panning = false;
        self.swallowed_lbutton = false;
        self.swallowed_rbutton = false;
    }

    fn detect_shake(&mut self, x: i32, y: i32, now: Instant) -> bool {
        if !self.shake_initialized {
            self.shake_initialized = true;
            self.last_shake_pt = (x, y);
            self.last_shake_time = now;
            return false;
        }
        let step_dx = x - self.last_shake_pt.0;
        self.last_shake_pt = (x, y);
        let elapsed = now.duration_since(self.last_shake_time).as_secs_f64();
        if elapsed > 0.45 {
            self.shake_count = 0;
            self.shake_accum_dx = 0;
            self.last_shake_dir = 0;
        }
        if step_dx == 0 {
            return false;
        }
        self.last_shake_time = now;
        let dir = if step_dx > 0 { 1 } else { -1 };
        if dir == self.last_shake_dir || self.last_shake_dir == 0 {
            self.shake_accum_dx += step_dx;
            self.last_shake_dir = dir;
        } else {
            // Reversed direction: count if prior leg traveled >= 30px
            if self.shake_accum_dx.abs() >= 30 {
                self.shake_count += 1;
            }
            self.shake_accum_dx = step_dx;
            self.last_shake_dir = dir;
            if self.shake_count >= 3 {
                self.shake_count = 0;
                self.shake_accum_dx = 0;
                return true;
            }
        }
        false
    }
}

pub struct MouseHookEngine {
    pub cfg: Arc<RwLock<AppConfig>>,
    pub osd: OSDManager,
    pub kvm: Arc<KVMManager>,
    pub kinetic_scroll: Arc<KineticScrollEngine>,
    running: Arc<AtomicBool>,
    monitor_running: Arc<AtomicBool>,
    hook_handle: Arc<AtomicU64>,
    hook_tid: Arc<AtomicU32>,
    state: Arc<Mutex<HookMutableState>>,
    on_profile_change: Arc<RwLock<Option<ProfileChangeFn>>>,
}

static GLOBAL_HOOK_ENGINE: OnceLock<Arc<MouseHookEngine>> = OnceLock::new();

impl MouseHookEngine {
    pub fn new(cfg: Arc<RwLock<AppConfig>>, osd: OSDManager) -> Arc<Self> {
        let osd_for_kvm = osd.clone();
        let toast_cb = Arc::new(move |title: &str, sub: &str| {
            osd_for_kvm.show_toast(title, sub, 1500);
        });
        let kvm = Arc::new(KVMManager::new(KVM_DEFAULT_PORT, Some(toast_cb)));
        kvm.start_server();

        let engine = Arc::new(Self {
            cfg,
            osd,
            kvm,
            kinetic_scroll: Arc::new(KineticScrollEngine::new()),
            running: Arc::new(AtomicBool::new(false)),
            monitor_running: Arc::new(AtomicBool::new(true)),
            hook_handle: Arc::new(AtomicU64::new(0)),
            hook_tid: Arc::new(AtomicU32::new(0)),
            state: Arc::new(Mutex::new(HookMutableState::default())),
            on_profile_change: Arc::new(RwLock::new(None)),
        });

        let _ = GLOBAL_HOOK_ENGINE.set(Arc::clone(&engine));

        // Background active window & profile auto-adjust watcher
        let mon_engine = Arc::clone(&engine);
        thread::spawn(move || {
            let mut counter: u32 = 0;
            while mon_engine.monitor_running.load(Ordering::Relaxed) {
                thread::sleep(Duration::from_millis(300));
                counter = counter.wrapping_add(1);
                if counter % 40 == 0 {
                    // Every ~12 seconds, maintain physical working set < 1.0 MB
                    compress_process_memory();
                }
                if !mon_engine.running.load(Ordering::Relaxed) {
                    continue;
                }
                let cur_proc = mon_engine.get_active_process_name(None);
                mon_engine.check_profile_transition(Some(cur_proc), None);
            }
        });

        engine
    }

    pub fn set_on_profile_change(&self, cb: ProfileChangeFn) {
        if let Ok(mut g) = self.on_profile_change.write() {
            *g = Some(cb);
        }
    }

    pub fn current_proc_name(&self) -> String {
        self.state
            .lock()
            .map(|s| s.current_proc_name.clone())
            .unwrap_or_default()
    }

    pub fn start(self: &Arc<Self>) {
        if self.running.swap(true, Ordering::SeqCst) {
            return;
        }
        let eng = Arc::clone(self);
        thread::spawn(move || unsafe {
            let hook = SetWindowsHookExW(
                WH_MOUSE_LL,
                Some(low_level_mouse_proc),
                std::ptr::null_mut(),
                0,
            );
            if hook.is_null() {
                eng.running.store(false, Ordering::SeqCst);
                return;
            }
            eng.hook_tid.store(GetCurrentThreadId(), Ordering::SeqCst);
            eng.hook_handle.store(hook as usize as u64, Ordering::SeqCst);

            let mut msg: MSG = std::mem::zeroed();
            while eng.running.load(Ordering::Relaxed) {
                let res = GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0);
                if res <= 0 {
                    break;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            eng.hook_tid.store(0, Ordering::SeqCst);
            let h = eng.hook_handle.swap(0, Ordering::SeqCst);
            if h != 0 {
                UnhookWindowsHookEx(h as usize as HHOOK);
            }
        });
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
        self.monitor_running.store(false, Ordering::SeqCst);
        self.kinetic_scroll.stop();
        self.kvm.stop();
        let tid = self.hook_tid.swap(0, Ordering::SeqCst);
        if tid != 0 {
            unsafe {
                PostThreadMessageW(tid, WM_QUIT, 0, 0);
            }
        }
        let h = self.hook_handle.swap(0, Ordering::SeqCst);
        if h != 0 {
            unsafe {
                UnhookWindowsHookEx(h as usize as HHOOK);
            }
        }
    }

    pub fn get_active_process_name(&self, pt: Option<POINT>) -> String {
        unsafe {
            let mut hwnd: HWND = std::ptr::null_mut();
            if let Some(p) = pt {
                let hwnd_pt = WindowFromPoint(p);
                if !hwnd_pt.is_null() {
                    hwnd = GetAncestor(hwnd_pt, GA_ROOT);
                }
            }
            if hwnd.is_null() {
                hwnd = GetForegroundWindow();
            }
            if hwnd.is_null() {
                return String::new();
            }

            let now = Instant::now();
            if let Ok(s) = self.state.lock() {
                if hwnd as usize == s.cached_hwnd
                    && now.duration_since(s.cached_hwnd_time) < Duration::from_millis(250)
                {
                    return s.cached_proc_name.clone();
                }
            }

            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == 0 {
                return String::new();
            }

            let h_proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            let proc_name = if h_proc.is_null() {
                String::new()
            } else {
                let mut buf = [0u16; 512];
                let mut size: u32 = buf.len() as u32;
                let ok = QueryFullProcessImageNameW(h_proc, 0, buf.as_mut_ptr(), &mut size);
                CloseHandle(h_proc);

                if ok == 0 || size == 0 {
                    String::new()
                } else {
                    let full = String::from_utf16_lossy(&buf[..size as usize]);
                    std::path::Path::new(&full)
                        .file_name()
                        .map(|n| n.to_string_lossy().to_lowercase())
                        .unwrap_or_default()
                }
            };

            if let Ok(mut s) = self.state.lock() {
                s.cached_hwnd = hwnd as usize;
                s.cached_hwnd_time = now;
                s.cached_proc_name = proc_name.clone();
            }
            proc_name
        }
    }

    pub fn get_active_profile(&self, cur_proc: &str) -> Profile {
        let cfg = match self.cfg.read() {
            Ok(g) => g,
            Err(_) => return Profile::default(),
        };
        match_profile_for_process(&cfg.profiles, cur_proc)
    }

    pub fn check_profile_transition(&self, cur_proc: Option<String>, pt: Option<POINT>) {
        let proc_name = cur_proc.unwrap_or_else(|| self.get_active_process_name(pt));
        let active_prof = self.get_active_profile(&proc_name);
        let p_name = active_prof.name.clone();
        let notify_flag = self
            .cfg
            .read()
            .map(|c| c.general.notify_on_profile_switch)
            .unwrap_or(false);

        let (changed, should_notify) = {
            let mut st = match self.state.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            if st.current_proc_name != proc_name {
                st.current_proc_name = proc_name.clone();
            }
            if p_name != st.current_active_profile_name {
                let old_name = st.current_active_profile_name.clone();
                st.current_active_profile_name = p_name.clone();
                (true, notify_flag && !old_name.is_empty())
            } else {
                (false, false)
            }
        };

        if changed {
            if let Ok(cb_guard) = self.on_profile_change.read() {
                if let Some(ref cb) = *cb_guard {
                    cb(active_prof, proc_name.clone());
                }
            }
            if should_notify {
                let disp = if proc_name.is_empty() {
                    "Universal".to_string()
                } else {
                    capitalize_first(&proc_name)
                };
                self.osd
                    .show_toast(&format!("Profile: {}", p_name), &format!("Auto-adjusted for {}", disp), 1300);
            }
        }
    }

    fn toggle_always_on_top(&self, hwnd: HWND) {
        unsafe {
            let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
            let is_topmost = (ex_style & WS_EX_TOPMOST) != 0;
            let target = if is_topmost {
                HWND_NOTOPMOST
            } else {
                HWND_TOPMOST
            };
            SetWindowPos(hwnd, target, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);

            let mut buf = [0u16; 256];
            let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) as usize;
            let win_title = if len > 0 {
                String::from_utf16_lossy(&buf[..len])
            } else {
                "Window".into()
            };
            let short: String = win_title.chars().take(30).collect();

            if is_topmost {
                self.osd
                    .show_toast("Window Unpinned", &format!("Normal: {}", short), 1500);
            } else {
                self.osd
                    .show_toast("Window Pinned on Top", &format!("Sticky: {}", short), 1500);
            }
        }
    }

    fn teleport_cursor_to_next_monitor(&self, cur_pt: POINT) {
        let mut monitors: Vec<RECT> = Vec::new();
        unsafe extern "system" fn mon_enum(
            _hmon: HMONITOR,
            _hdc: HDC,
            lprc: *mut RECT,
            lparam: LPARAM,
        ) -> BOOL {
            let list = &mut *(lparam as *mut Vec<RECT>);
            if !lprc.is_null() {
                list.push(*lprc);
            }
            1
        }
        unsafe {
            EnumDisplayMonitors(
                std::ptr::null_mut(),
                std::ptr::null(),
                Some(mon_enum),
                (&mut monitors as *mut Vec<RECT>) as LPARAM,
            );
        }
        if monitors.len() <= 1 {
            self.osd
                .show_toast("Single Monitor Active", "Teleport requires 2+ screens", 1500);
            return;
        }
        let mut cur_idx = 0usize;
        for (i, r) in monitors.iter().enumerate() {
            if cur_pt.x >= r.left && cur_pt.x < r.right && cur_pt.y >= r.top && cur_pt.y < r.bottom
            {
                cur_idx = i;
                break;
            }
        }
        let next_idx = (cur_idx + 1) % monitors.len();
        let nr = monitors[next_idx];
        let cx = (nr.left + nr.right) / 2;
        let cy = (nr.top + nr.bottom) / 2;
        unsafe {
            SetCursorPos(cx, cy);
        }
        self.osd.show_toast(
            "Cursor Teleported",
            &format!("Active on Monitor {}", next_idx + 1),
            1500,
        );
    }

    fn toggle_mic_mute(&self) {
        thread::spawn(|| unsafe {
            SendMessageTimeoutW(
                HWND_BROADCAST_PTR,
                WM_APPCOMMAND,
                0,
                (44isize) << 16,
                SMTO_ABORTIFHUNG,
                100,
                std::ptr::null_mut(),
            );
        });
        let muted = if let Ok(mut s) = self.state.lock() {
            s.mic_is_muted = !s.mic_is_muted;
            s.mic_is_muted
        } else {
            false
        };
        let status = if muted {
            "MICROPHONE MUTED"
        } else {
            "MICROPHONE LIVE"
        };
        self.osd
            .show_toast(status, "Universal Meeting Audio Toggle", 1500);
    }

    fn dispatch_xbutton_action(
        &self,
        prof: &Profile,
        tap_key: &str,
        hold_key: &str,
        dur_ms: u64,
        thresh_ms: u64,
        xbtn_id: u16,
    ) {
        let tap = prof.buttons.get(tap_key).map(String::as_str).unwrap_or("");
        let action = if dur_ms >= thresh_ms {
            let lp = prof.buttons.get(hold_key).map(String::as_str).unwrap_or("");
            if is_active_action(lp) { lp } else { tap }
        } else {
            tap
        };
        if is_active_action(action) {
            execute_action_async(action);
        } else {
            click_mouse_synthetic(MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, xbtn_id as i32);
        }
    }

    fn handle_middle_button(
        &self,
        wparam: u32,
        info: &MSLLHOOKSTRUCT,
        f: &HookFlags,
        active_prof: Option<&Profile>,
    ) -> bool {
        let pt = info.pt;
        if wparam == WM_MBUTTONDOWN {
            if is_vk_down(VK_SHIFT) && f.mic_mute {
                if let Ok(mut st) = self.state.lock() {
                    st.mbutton_modifier_consumed = true;
                }
                self.toggle_mic_mute();
                return true;
            }
            if is_vk_down(VK_CONTROL) && f.teleport {
                if let Ok(mut st) = self.state.lock() {
                    st.mbutton_modifier_consumed = true;
                }
                self.teleport_cursor_to_next_monitor(pt);
                return true;
            }
        }

        let m_action = active_prof
            .and_then(|p| p.buttons.get("Middle Button"))
            .map(String::as_str)
            .unwrap_or("");
        let has_m_action = f.smart_remap && is_active_action(m_action);
        let pin_hit = f.pin_enabled && !has_m_action && is_point_on_caption(pt);

        if wparam == WM_MBUTTONDOWN {
            if !(has_m_action || f.dev_enabled || pin_hit) {
                return false;
            }
            let seq = self
                .state
                .lock()
                .map(|mut st| {
                    st.mbutton_modifier_consumed = false;
                    st.mbutton_down_time = Some(Instant::now());
                    st.mbutton_is_held = false;
                    st.mbutton_seq = st.mbutton_seq.wrapping_add(1);
                    if f.dev_enabled {
                        st.current_device_selection = f.dev_active_idx;
                    }
                    st.mbutton_seq
                })
                .unwrap_or(0);

            if f.dev_enabled {
                let threshold_ms = f.dev_hold_ms.max(100);
                let devices = self.device_list();
                let st_arc = Arc::clone(&self.state);
                let osd_clone = self.osd.clone();
                thread::spawn(move || {
                    thread::sleep(Duration::from_millis(threshold_ms));
                    let sel = st_arc.lock().ok().and_then(|mut st| {
                        (st.mbutton_down_time.is_some() && st.mbutton_seq == seq).then(|| {
                            st.mbutton_is_held = true;
                            st.current_device_selection
                        })
                    });
                    if let Some(active_sel) = sel {
                        osd_clone.show_device_switcher(devices, active_sel);
                    }
                });
            }
            return true;
        }

        if wparam == WM_MOUSEWHEEL && f.dev_enabled {
            let is_held = self.state.lock().map(|s| s.mbutton_is_held).unwrap_or(false);
            if is_held {
                let devices = self.device_list();
                if !devices.is_empty() {
                    let n = devices.len();
                    let delta = wheel_delta(info);
                    let new_sel = self
                        .state
                        .lock()
                        .map(|mut s| {
                            s.current_device_selection = if delta > 0 {
                                (s.current_device_selection + n - 1) % n
                            } else {
                                (s.current_device_selection + 1) % n
                            };
                            s.current_device_selection
                        })
                        .unwrap_or(0);
                    self.osd.show_device_switcher(devices, new_sel);
                    return true;
                }
            }
            return false;
        }

        if wparam != WM_MBUTTONUP {
            return false;
        }

        let (was_consumed, was_held, dur_ms, sel_idx, down_tracked) = self
            .state
            .lock()
            .map(|mut st| {
                let consumed = std::mem::replace(&mut st.mbutton_modifier_consumed, false);
                let tracked = st.mbutton_down_time.is_some();
                let d = st.mbutton_down_time.take().map(|t| t.elapsed().as_millis() as u64).unwrap_or(0);
                let held = std::mem::replace(&mut st.mbutton_is_held, false);
                (consumed, held, d, st.current_device_selection, tracked)
            })
            .unwrap_or((false, false, 0, 0, false));

        if was_consumed {
            return true;
        }
        if !down_tracked {
            return false;
        }

        if was_held {
            self.osd.hide_device_switcher();
            let target_opt = self.cfg.write().ok().and_then(|mut c| {
                c.modules.device_switcher.active_device_index = sel_idx;
                c.modules.device_switcher.devices.get(sel_idx).cloned()
            });
            if let Some(target) = target_opt {
                if target.is_local {
                    self.kvm.disconnect_remote();
                    if f.notify_device_switch {
                        self.osd.show_toast(&format!("Active Device: {}", target.name), "Controlling Local PC", 1500);
                    }
                } else {
                    let (remote_ip, t_port, t_name) = (target.ip.clone(), target.port, target.name.clone());
                    if f.notify_device_switch {
                        self.osd.show_toast(&format!("Connecting to {}...", t_name), &format!("IP: {}:{}", remote_ip, t_port), 1500);
                    }
                    let (osd_ok, osd_err) = (self.osd.clone(), self.osd.clone());
                    let cfg_err = Arc::clone(&self.cfg);
                    let notify = f.notify_device_switch;
                    self.kvm.connect_to_remote(
                        remote_ip,
                        t_port,
                        move |_| {
                            if notify {
                                osd_ok.show_toast(&format!("Connected to {}", t_name), "Remote KVM Active", 1500);
                            }
                        },
                        move |_, _| {
                            if let Ok(mut c) = cfg_err.write() {
                                c.modules.device_switcher.active_device_index = 0;
                            }
                            if notify {
                                osd_err.show_toast("Remote Connection Failed", "Falling back to Local PC", 1800);
                            }
                        },
                    );
                }
            }
            return true;
        }

        if f.pin_enabled && dur_ms < 350 && !has_m_action {
            unsafe {
                let root_hwnd = GetAncestor(WindowFromPoint(pt), GA_ROOT);
                if !root_hwnd.is_null() {
                    let lparam = ((pt.y as isize) << 16) | ((pt.x as isize) & 0xFFFF);
                    let mut hit: usize = 0;
                    if SendMessageTimeoutW(root_hwnd, WM_NCHITTEST, 0, lparam, SMTO_ABORTIFHUNG, 50, &mut hit) != 0
                        && hit == HTCAPTION as usize
                    {
                        self.toggle_always_on_top(root_hwnd);
                        return true;
                    }
                }
            }
        }

        if has_m_action {
            execute_action_async(m_action);
            return true;
        }

        click_mouse_synthetic(MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, 0);
        true
    }

    fn handle_xbuttons(
        &self,
        wparam: u32,
        info: &MSLLHOOKSTRUCT,
        f: &HookFlags,
        active_prof: Option<&Profile>,
    ) -> bool {
        if !(f.smart_remap || f.canvas_pan || f.ai_ring) {
            return false;
        }
        let pt = info.pt;
        let btn_id = (info.mouseData >> 16) as u16;
        if wparam == WM_XBUTTONDOWN {
            let capture_x1 = btn_id == XBUTTON1_ID && (f.smart_remap || f.canvas_pan);
            let capture_x2 = btn_id == XBUTTON2_ID && (f.smart_remap || f.ai_ring);
            if capture_x1 || capture_x2 {
                if let Ok(mut st) = self.state.lock() {
                    if btn_id == XBUTTON1_ID {
                        st.xbutton1_down_time = Some(Instant::now());
                        st.pan_start_pt = (pt.x, pt.y);
                        st.is_canvas_panning = false;
                    } else {
                        st.xbutton2_down_time = Some(Instant::now());
                        st.button5_tap_seq = st.button5_tap_seq.wrapping_add(1);
                    }
                }
                return true;
            }
            return false;
        }
        if wparam != WM_XBUTTONUP {
            return false;
        }
        if btn_id == XBUTTON1_ID {
            let (tracked, dur_ms, was_panning) = self
                .state
                .lock()
                .map(|mut st| {
                    let tr = st.xbutton1_down_time.is_some();
                    let d = st.xbutton1_down_time.take().map(|t| t.elapsed().as_millis() as u64).unwrap_or(0);
                    (tr, d, std::mem::replace(&mut st.is_canvas_panning, false))
                })
                .unwrap_or((false, 0, false));
            if !tracked {
                return false;
            }
            if !was_panning {
                if f.smart_remap {
                    if let Some(prof) = active_prof {
                        self.dispatch_xbutton_action(
                            prof,
                            "Button 4 (Side Down)",
                            "Button 4 (Long Press)",
                            dur_ms,
                            f.smart_hold_ms,
                            XBUTTON1_ID,
                        );
                    }
                } else {
                    click_mouse_synthetic(MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, XBUTTON1_ID as i32);
                }
            }
            return true;
        }
        if btn_id == XBUTTON2_ID && (f.smart_remap || f.ai_ring) {
            let (tracked, dur_ms, is_double_click, tap_seq) = self
                .state
                .lock()
                .map(|mut st| {
                    let tr = st.xbutton2_down_time.is_some();
                    let now = Instant::now();
                    let d = st.xbutton2_down_time.take().map(|t| t.elapsed().as_millis() as u64).unwrap_or(0);
                    let dbl = f.ai_ring
                        && st
                            .last_button5_up_time
                            .is_some_and(|t| now.duration_since(t) < Duration::from_millis(320));
                    if dbl {
                        st.last_button5_up_time = None;
                        st.button5_tap_seq = st.button5_tap_seq.wrapping_add(1);
                        (tr, d, true, st.button5_tap_seq)
                    } else {
                        st.last_button5_up_time = Some(now);
                        st.button5_tap_seq = st.button5_tap_seq.wrapping_add(1);
                        (tr, d, false, st.button5_tap_seq)
                    }
                })
                .unwrap_or((false, 0, false, 0));

            if !tracked {
                return false;
            }

            if is_double_click {
                let osd_ai = self.osd.clone();
                let cb = Arc::new(move |act_name: &str| {
                    execute_action_async("Copy (Ctrl+C)");
                    thread::sleep(Duration::from_millis(120));
                    osd_ai.show_toast(&format!("AI: {}", act_name), "Selection copied to clipboard", 1500);
                });
                self.osd.show_ai_ring(pt.x, pt.y, cb);
                return true;
            }

            if f.smart_remap {
                if let Some(prof) = active_prof.cloned() {
                    if !f.ai_ring || dur_ms >= f.smart_hold_ms {
                        self.dispatch_xbutton_action(
                            &prof,
                            "Button 5 (Side Up)",
                            "Button 5 (Long Press)",
                            dur_ms,
                            f.smart_hold_ms,
                            XBUTTON2_ID,
                        );
                    } else {
                        let st_arc = Arc::clone(&self.state);
                        let smart_ms = f.smart_hold_ms;
                        thread::spawn(move || {
                            thread::sleep(Duration::from_millis(325));
                            let still_single = st_arc
                                .lock()
                                .map(|st| st.button5_tap_seq == tap_seq)
                                .unwrap_or(false);
                            if still_single {
                                let tap = prof.buttons.get("Button 5 (Side Up)").map(String::as_str).unwrap_or("");
                                let _ = smart_ms;
                                if is_active_action(tap) {
                                    execute_action_async(tap);
                                } else {
                                    click_mouse_synthetic(MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, XBUTTON2_ID as i32);
                                }
                            }
                        });
                    }
                }
            } else {
                let st_arc = Arc::clone(&self.state);
                thread::spawn(move || {
                    thread::sleep(Duration::from_millis(325));
                    let still_single = st_arc
                        .lock()
                        .map(|st| st.button5_tap_seq == tap_seq)
                        .unwrap_or(false);
                    if still_single {
                        click_mouse_synthetic(MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, XBUTTON2_ID as i32);
                    }
                });
            }
            return true;
        }
        false
    }

    fn device_list(&self) -> Vec<crate::config::KvmDevice> {
        self.cfg
            .read()
            .map(|c| c.modules.device_switcher.devices.clone())
            .unwrap_or_default()
    }

    fn handle_mouse_event(self: &Arc<Self>, wparam: u32, info: &MSLLHOOKSTRUCT) -> bool {
        let pt = info.pt;

        // Ignore injected events from our own smooth scroll / passthrough / KVM
        if (info.flags & 1) != 0 {
            return false;
        }

        // 0. Check Game Auto-Bypass using foreground app & snapshot lightweight flags
        let cur_proc = self.get_active_process_name(None);
        let is_move = wparam == WM_MOUSEMOVE;
        let (f, active_prof) = {
            let cfg = match self.cfg.read() {
                Ok(g) => g,
                Err(_) => return false,
            };
            let bypassed = cfg.general.game_auto_bypass
                && cfg
                    .general
                    .game_blacklist
                    .iter()
                    .any(|g| g.eq_ignore_ascii_case(&cur_proc));
            let prof = (!bypassed && !is_move).then(|| match_profile_for_process(&cfg.profiles, &cur_proc));
            (HookFlags::from_config(bypassed, &cfg), prof)
        };

        if f.bypassed {
            self.kinetic_scroll.clear();
            if !is_move {
                if let Ok(mut st) = self.state.lock() {
                    st.clear_transient();
                }
            }
            return false;
        }

        if !is_move {
            self.check_profile_transition(Some(cur_proc), None);
        }

        // Forward remote KVM input asynchronously if controlling external device (and suppress local actions)
        if self.kvm.is_client_active() {
            if matches!(wparam, WM_MBUTTONDOWN | WM_MBUTTONUP) || (wparam == WM_MOUSEWHEEL && self.state.lock().map(|s| s.mbutton_is_held).unwrap_or(false)) {
                if self.handle_middle_button(wparam, info, &f, active_prof.as_ref()) {
                    return true;
                }
            }
            let pkt_opt = match wparam {
                WM_MOUSEMOVE => {
                    let (vx, vy, vw, vh) = unsafe {
                        (
                            GetSystemMetrics(SM_XVIRTUALSCREEN),
                            GetSystemMetrics(SM_YVIRTUALSCREEN),
                            GetSystemMetrics(SM_CXVIRTUALSCREEN).max(1),
                            GetSystemMetrics(SM_CYVIRTUALSCREEN).max(1),
                        )
                    };
                    let nx = (((pt.x - vx) as i64 * 10000) / (vw as i64 - 1).max(1)).clamp(0, 10000);
                    let ny = (((pt.y - vy) as i64 * 10000) / (vh as i64 - 1).max(1)).clamp(0, 10000);
                    Some(format!("NMOVE {} {}", nx, ny))
                }
                WM_MOUSEWHEEL => Some(format!("WHEEL {}", wheel_delta(info))),
                WM_MOUSEHWHEEL => Some(format!("HWHEEL {}", wheel_delta(info))),
                WM_LBUTTONDOWN => Some("LDOWN".into()),
                WM_LBUTTONUP => Some("LUP".into()),
                WM_RBUTTONDOWN => Some("RDOWN".into()),
                WM_RBUTTONUP => Some("RUP".into()),
                WM_MBUTTONDOWN => Some("MDOWN".into()),
                WM_MBUTTONUP => Some("MUP".into()),
                _ => None,
            };
            if let Some(pkt) = pkt_opt {
                self.kvm.send_mouse_packet(&pkt);
                return !is_move;
            }
        }

        // 1. Shake-to-Find Spotlight
        if is_move && f.shake_spotlight {
            let now = Instant::now();
            let trigger_spot = self
                .state
                .lock()
                .map(|mut st| st.detect_shake(pt.x, pt.y, now))
                .unwrap_or(false);
            if trigger_spot {
                self.osd.show_shake_spotlight(pt.x, pt.y);
            }
        }

        // 2. Anywhere Window Drag & Resize (Alt + Left/Right Click)
        if f.anywhere_drag {
            match wparam {
                WM_LBUTTONDOWN | WM_RBUTTONDOWN if is_vk_down(VK_MENU) => {
                    let is_resize = wparam == WM_RBUTTONDOWN;
                    if is_resize && !f.anywhere_resize {
                        // resize explicitly disabled in schema
                    } else if let Some((root_hwnd, mut orig_rect)) = root_window_rect(pt) {
                        unsafe {
                            let style = GetWindowLongW(root_hwnd, GWL_STYLE) as u32;
                            if (style & WS_MAXIMIZE) != 0 {
                                ShowWindow(root_hwnd, SW_RESTORE);
                                GetWindowRect(root_hwnd, &mut orig_rect);
                            }
                        }
                        if let Ok(mut st) = self.state.lock() {
                            st.alt_win_op = Some(AltWinOp {
                                is_resize,
                                hwnd: root_hwnd as usize,
                                start_pt: (pt.x, pt.y),
                                orig_rect,
                            });
                        }
                        return true;
                    }
                }
                WM_MOUSEMOVE => {
                    let op_info = self.state.lock().ok().and_then(|st| {
                        st.alt_win_op.as_ref().map(|op| (op.is_resize, op.hwnd, op.start_pt, op.orig_rect))
                    });
                    if let Some((is_resize, hwnd_u, start, orig)) = op_info {
                        let (dx, dy) = (pt.x - start.0, pt.y - start.1);
                        unsafe {
                            if is_resize {
                                SetWindowPos(
                                    hwnd_u as HWND,
                                    std::ptr::null_mut(),
                                    orig.left,
                                    orig.top,
                                    (orig.right - orig.left + dx).max(180),
                                    (orig.bottom - orig.top + dy).max(120),
                                    SWP_NOMOVE | SWP_NOZORDER | SWP_ASYNCWINDOWPOS,
                                );
                            } else {
                                SetWindowPos(
                                    hwnd_u as HWND,
                                    std::ptr::null_mut(),
                                    orig.left + dx,
                                    orig.top + dy,
                                    0,
                                    0,
                                    SWP_NOSIZE | SWP_NOZORDER | SWP_ASYNCWINDOWPOS,
                                );
                            }
                        }
                        return false;
                    }
                }
                WM_LBUTTONUP | WM_RBUTTONUP => {
                    let target_resize = wparam == WM_RBUTTONUP;
                    let ended = self
                        .state
                        .lock()
                        .map(|mut st| {
                            if st.alt_win_op.as_ref().is_some_and(|op| op.is_resize == target_resize) {
                                st.alt_win_op = None;
                                true
                            } else {
                                false
                            }
                        })
                        .unwrap_or(false);
                    if ended {
                        return true;
                    }
                }
                _ => {}
            }
        }

        // 3. 360° Canvas Pan (Button 4 + Drag; pan_start_pt remains anchored while WM_MOUSEMOVE is swallowed)
        if f.canvas_pan && is_move {
            let pan_delta = self.state.lock().ok().and_then(|mut st| {
                st.xbutton1_down_time.and_then(|_| {
                    let (dx, dy) = (pt.x - st.pan_start_pt.0, pt.y - st.pan_start_pt.1);
                    let threshold = if st.is_canvas_panning { 1 } else { 3 };
                    (dx.abs() >= threshold || dy.abs() >= threshold).then(|| {
                        st.is_canvas_panning = true;
                        (dx, dy)
                    })
                })
            });
            if let Some((dx, dy)) = pan_delta {
                unsafe {
                    if dx != 0 {
                        mouse_event(MOUSEEVENTF_HWHEEL, 0, 0, -dx * 6, 0);
                    }
                    if dy != 0 {
                        mouse_event(MOUSEEVENTF_WHEEL, 0, 0, dy * 6, 0);
                    }
                }
                return true;
            }
        }

        // Swallow matching ButtonUp if Left/Right remap swallowed ButtonDown
        if matches!(wparam, WM_LBUTTONUP | WM_RBUTTONUP) {
            let was_swallowed = self
                .state
                .lock()
                .map(|mut st| {
                    if wparam == WM_LBUTTONUP {
                        std::mem::replace(&mut st.swallowed_lbutton, false)
                    } else {
                        std::mem::replace(&mut st.swallowed_rbutton, false)
                    }
                })
                .unwrap_or(false);
            if was_swallowed {
                return true;
            }
        }
        if is_move {
            return false;
        }

        // 4. Taskbar Hover Volume
        if wparam == WM_MOUSEWHEEL && f.taskbar_vol && is_point_on_taskbar(pt) {
            unsafe {
                let vk = if wheel_delta(info) > 0 { VK_VOLUME_UP } else { VK_VOLUME_DOWN } as u8;
                for _ in 0..f.vol_step.clamp(1, 10) {
                    keybd_event(vk, 0, 0, 0);
                    keybd_event(vk, 0, KEYEVENTF_KEYUP, 0);
                }
            }
            return true;
        }

        // 5. Middle Button (Device Switcher, Mic Mute, Teleport, Pin on Top)
        if self.handle_middle_button(wparam, info, &f, active_prof.as_ref()) {
            return true;
        }

        // 6. Kinetic Smooth Scroll, Horizontal Wheel & Wheel Remap
        if wparam == WM_MOUSEWHEEL {
            let delta = wheel_delta(info) as i32;
            let key = if delta > 0 { "Wheel Up" } else { "Wheel Down" };
            if f.smart_remap {
                if let Some(w_act) = active_prof.as_ref().and_then(|p| p.buttons.get(key)) {
                    if is_active_action(w_act) {
                        execute_action_async(w_act);
                        return true;
                    }
                }
            }
            if f.smooth_enabled {
                let raw = if f.smooth_reverse { -delta } else { delta };
                self.kinetic_scroll.add_delta(raw, f.smooth_free_spin, f.smooth_inertia);
                return true;
            }
            if f.smooth_reverse {
                unsafe {
                    mouse_event(MOUSEEVENTF_WHEEL, 0, 0, -delta, 0);
                }
                return true;
            }
        } else if wparam == WM_MOUSEHWHEEL && f.smooth_reverse {
            let delta = wheel_delta(info) as i32;
            unsafe {
                mouse_event(MOUSEEVENTF_HWHEEL, 0, 0, -delta, 0);
            }
            return true;
        }

        // 7. Smart Button Remap (Button 4/5) + AI Ring + Left/Right remap
        if self.handle_xbuttons(wparam, info, &f, active_prof.as_ref()) {
            return true;
        }

        let lr_key = match wparam {
            WM_LBUTTONDOWN => Some("Left Button"),
            WM_RBUTTONDOWN => Some("Right Button"),
            _ => None,
        };
        if f.smart_remap {
            if let Some(key) = lr_key {
                if let Some(act) = active_prof.as_ref().and_then(|p| p.buttons.get(key)) {
                    if is_active_action(act) {
                        execute_action_async(act);
                        if let Ok(mut st) = self.state.lock() {
                            if wparam == WM_LBUTTONDOWN {
                                st.swallowed_lbutton = true;
                            } else {
                                st.swallowed_rbutton = true;
                            }
                        }
                        return true;
                    }
                }
            }
        }

        false
    }
}

pub fn match_profile_for_process(profiles: &[Profile], cur_proc: &str) -> Profile {
    let cur_low = cur_proc.trim().to_lowercase();
    if !cur_low.is_empty() {
        for p in profiles {
            for proc_item in p.process.split(',') {
                if proc_item.trim().eq_ignore_ascii_case(&cur_low) {
                    return p.clone();
                }
            }
        }
    }
    for p in profiles {
        if p.process.trim() == "*" {
            return p.clone();
        }
    }
    profiles.first().cloned().unwrap_or_default()
}

pub fn capitalize_first(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        None => String::new(),
        Some(f) => f.to_uppercase().collect::<String>() + chars.as_str(),
    }
}

unsafe extern "system" fn low_level_mouse_proc(
    n_code: i32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if n_code >= 0 && lparam != 0 {
        if let Some(eng) = GLOBAL_HOOK_ENGINE.get() {
            let info = &*(lparam as *const MSLLHOOKSTRUCT);
            if eng.handle_mouse_event(wparam as u32, info) {
                return 1;
            }
        }
    }
    CallNextHookEx(std::ptr::null_mut(), n_code, wparam, lparam)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::default_profiles;

    #[test]
    fn test_profile_matching_auto_adjust() {
        let profiles = default_profiles();
        assert_eq!(
            match_profile_for_process(&profiles, "code.exe").name,
            "Coding & Web Dev (Visual Studio Code)"
        );
        assert_eq!(
            match_profile_for_process(&profiles, "CHROME.EXE").name,
            "Web Browser & Research (Google Chrome)"
        );
        assert_eq!(
            match_profile_for_process(&profiles, "excel.exe").name,
            "Spreadsheet & Data (Microsoft Excel)"
        );
        assert_eq!(
            match_profile_for_process(&profiles, "notepad.exe").name,
            "Default (Global)"
        );
    }

    #[test]
    fn test_action_keystroke_parser() {
        assert_eq!(parse_action_vks("** No Change (Passthrough) **"), Vec::<u8>::new());
        assert_eq!(parse_action_vks("Undo (Ctrl+Z)"), vec![0x11, b'Z']);
        assert_eq!(
            parse_action_vks("Snipping Tool / Screenshot (Win+Shift+S)"),
            vec![0x5B, 0x10, b'S']
        );
        assert_eq!(parse_action_vks("Go to Definition (F12)"), vec![0x7B]);
        assert_eq!(parse_action_vks("Volume Up"), vec![VK_VOLUME_UP as u8]);
    }

    #[test]
    fn test_kinetic_scroll_physics() {
        let engine = KineticScrollEngine::new();
        engine.add_delta(120, true, 0.88);
        assert!(engine.current_momentum() > 0.0);
        // Reverse cancels opposing momentum
        engine.add_delta(-120, false, 0.88);
        assert!(engine.current_momentum() < 0.0);
        engine.stop();
    }

    #[test]
    fn test_extended_keys_shell_guard_and_transient_reset() {
        assert_eq!(parse_action_vks("Zoom In (Ctrl+=)"), vec![0x11, 0xBB]);
        assert_eq!(parse_action_vks("Zoom Out (Ctrl+-)"), vec![0x11, 0xBD]);
        assert_eq!(parse_action_vks("Snippet (Ctrl+.)"), vec![0x11, 0xBE]);
        assert_eq!(parse_action_vks("CapsLock"), vec![0x14]);
        assert!(is_extended_vk(0x5B));
        assert!(is_extended_vk(0x2E));
        assert!(!is_extended_vk(b'C'));

        assert!(is_shell_window_class("Shell_TrayWnd"));
        assert!(is_shell_window_class("Progman"));
        assert!(!is_shell_window_class("Chrome_WidgetWin_1"));

        let mut st = HookMutableState::default();
        st.swallowed_lbutton = true;
        st.swallowed_rbutton = true;
        st.mbutton_is_held = true;
        st.is_canvas_panning = true;
        let prev_seq = st.mbutton_seq;
        st.clear_transient();
        assert!(!st.swallowed_lbutton);
        assert!(!st.swallowed_rbutton);
        assert!(!st.mbutton_is_held);
        assert!(!st.is_canvas_panning);
        assert_eq!(st.mbutton_seq, prev_seq + 1);
    }

    #[test]
    fn test_action_parser_edge_cases() {
        assert_eq!(parse_action_vks("Test (1) (Ctrl+A)"), vec![0x11, b'A']);
        assert_eq!(parse_action_vks("Ctrl++"), vec![0x11, 0xBB]);
        assert_eq!(parse_action_vks("F13"), vec![0x7C]);

        assert!(is_taskbar_class("Shell_TrayWnd"));
        assert!(is_taskbar_class("Shell_SecondaryTrayWnd"));
        assert!(!is_taskbar_class("Progman"));
        assert!(!is_taskbar_class("WorkerW"));

        let mut st = HookMutableState::default();
        let t0 = Instant::now();
        assert!(!st.detect_shake(100, 100, t0));
        assert!(!st.detect_shake(145, 100, t0 + Duration::from_millis(20)));
        assert!(!st.detect_shake(100, 100, t0 + Duration::from_millis(50)));
        assert!(!st.detect_shake(145, 100, t0 + Duration::from_millis(80)));
        assert!(st.detect_shake(100, 100, t0 + Duration::from_millis(110)));
    }
}
