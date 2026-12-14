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

use crate::config::{
    compress_process_memory, game_cursor_color_hex, is_active_action, is_extended_vk,
    parse_action_vks, to_wide, AppConfig, Profile,
};
use crate::network_kvm::KVMManager;
use super::osd::{GameCursorState, OSDManager};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock, RwLock};
use std::thread;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{
    BOOL, CloseHandle, GetLastError, ERROR_ACCESS_DENIED, HWND, LPARAM, LRESULT, POINT, RECT,
    WPARAM,
};
use windows_sys::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, MonitorFromPoint, HDC, HMONITOR, MONITORINFO,
    MONITOR_DEFAULTTONEAREST,
};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows_sys::Win32::System::Threading::{
    GetCurrentThreadId, OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, MOUSEEVENTF_HWHEEL, MOUSEEVENTF_MIDDLEDOWN,
    MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_WHEEL, MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, MOUSEINPUT,
    VK_CONTROL, VK_MENU, VK_SHIFT, VK_VOLUME_DOWN, VK_VOLUME_UP,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetAncestor, GetClassNameW, GetCursorPos,
    GetForegroundWindow, GetMessageW, GetSystemMetrics, GetWindowLongW, GetWindowRect,
    GetWindowTextW, GetWindowThreadProcessId, PostThreadMessageW, SendMessageTimeoutW,
    SetCursorPos, SetWindowPos, SetWindowsHookExW, ShowWindow, TranslateMessage,
    UnhookWindowsHookEx, WindowFromPoint, GA_ROOT, GWL_EXSTYLE, GWL_STYLE, HHOOK, HTCAPTION,
    HWND_NOTOPMOST, HWND_TOPMOST, MSG, MSLLHOOKSTRUCT, SMTO_ABORTIFHUNG, SM_CXSCREEN,
    SM_CXVIRTUALSCREEN, SM_CYSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
    SWP_ASYNCWINDOWPOS, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_RESTORE, WH_MOUSE_LL,
    WM_APPCOMMAND, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEHWHEEL,
    WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCHITTEST, WM_QUIT, WM_RBUTTONDOWN, WM_RBUTTONUP,
    WM_XBUTTONDOWN, WM_XBUTTONUP, WS_EX_TOPMOST, WS_MAXIMIZE,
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
                    send_mouse_input(MOUSEEVENTF_WHEEL, step as u32);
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
// SENDINPUT ATOMIC EXECUTOR & CLIPBOARD HELPER
// =========================================================================
fn send_mouse_input(flags: u32, mouse_data: u32) {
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

fn send_key_batch(vks: &[u8]) {
    if vks.is_empty() {
        return;
    }
    let mut inputs = Vec::with_capacity(vks.len() * 2);
    for &vk in vks {
        let ext = if is_extended_vk(vk) { KEYEVENTF_EXTENDEDKEY } else { 0 };
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk as u16,
                    wScan: 0,
                    dwFlags: ext,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        });
    }
    for &vk in vks.iter().rev() {
        let ext = if is_extended_vk(vk) { KEYEVENTF_EXTENDEDKEY } else { 0 };
        inputs.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk as u16,
                    wScan: 0,
                    dwFlags: KEYEVENTF_KEYUP | ext,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        });
    }
    unsafe {
        SendInput(inputs.len() as u32, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32);
    }
}

pub fn execute_action_async(action_str: &str) -> bool {
    let vks = parse_action_vks(action_str);
    if vks.is_empty() {
        return false;
    }
    thread::spawn(move || send_key_batch(&vks));
    true
}

fn ai_instruction_prefix(action_name: &str) -> &'static str {
    match action_name {
        "Summarize Text" => "Summarize the key points of the following text:\n\n",
        "Polish & Rephrase" => "Polish and improve the clarity and tone of the following text:\n\n",
        "Instant Translate" => "Translate the following text naturally:\n\n",
        "Explain Code Logic" => "Explain step-by-step how the following code works:\n\n",
        _ => "",
    }
}

fn format_clipboard_with_ai_prompt(prefix: &str) -> bool {
    const CF_UNICODETEXT: u32 = 13;
    if prefix.is_empty() {
        return false;
    }
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return false;
        }
        let h_data = GetClipboardData(CF_UNICODETEXT);
        let text = if !h_data.is_null() {
            let ptr = GlobalLock(h_data) as *const u16;
            let s = if !ptr.is_null() {
                let mut len = 0usize;
                while *ptr.add(len) != 0 && len < 262_144 {
                    len += 1;
                }
                let raw = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len));
                GlobalUnlock(h_data);
                raw
            } else {
                String::new()
            };
            s
        } else {
            String::new()
        };

        if text.trim().is_empty() {
            CloseClipboard();
            return false;
        }

        let formatted = format!("{}{}", prefix, text.trim());
        let wide = to_wide(&formatted);
        let bytes = wide.len() * std::mem::size_of::<u16>();
        let h_mem = GlobalAlloc(GMEM_MOVEABLE, bytes);
        let ok = if !h_mem.is_null() {
            let dst = GlobalLock(h_mem) as *mut u16;
            if !dst.is_null() {
                std::ptr::copy_nonoverlapping(wide.as_ptr(), dst, wide.len());
                GlobalUnlock(h_mem);
                EmptyClipboard();
                !SetClipboardData(CF_UNICODETEXT, h_mem).is_null()
            } else {
                false
            }
        } else {
            false
        };
        CloseClipboard();
        ok
    }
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
    let inputs = [
        INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: 0,
                    dy: 0,
                    mouseData: data as u32,
                    dwFlags: down,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        },
        INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dx: 0,
                    dy: 0,
                    mouseData: data as u32,
                    dwFlags: up,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        },
    ];
    unsafe {
        SendInput(2, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32);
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
    shake_threshold_px: i32,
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
            shake_threshold_px: m.shake_spotlight.threshold_px.clamp(30, 200),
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
    uipi_blocked: bool,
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
            swallowed_lbutton: false,
            swallowed_rbutton: false,
            shake_initialized: false,
            last_shake_pt: (0, 0),
            shake_accum_dx: 0,
            last_shake_dir: 0,
            last_shake_time: Instant::now(),
            shake_count: 0,
            uipi_blocked: false,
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

    fn detect_shake(&mut self, x: i32, y: i32, now: Instant, threshold_px: i32) -> bool {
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
            // Reversed direction: count if prior leg traveled >= threshold_px
            if self.shake_accum_dx.abs() >= threshold_px.clamp(30, 200) {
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
        let (init_enabled, init_port, init_key, init_peers) = cfg
            .read()
            .map(|c| {
                (
                    c.modules.device_switcher.enabled,
                    c.kvm_listen_port(),
                    c.modules.device_switcher.pairing_key.clone(),
                    c.kvm_allowed_peers(),
                )
            })
            .unwrap_or((true, 15100, String::new(), Vec::new()));
        let kvm = Arc::new(KVMManager::new(init_port, Some(toast_cb)));
        kvm.sync_server(init_enabled, init_port, init_key, init_peers);

        let engine = Arc::new(Self {
            cfg: Arc::clone(&cfg),
            osd,
            kvm: Arc::clone(&kvm),
            kinetic_scroll: Arc::new(KineticScrollEngine::new()),
            running: Arc::new(AtomicBool::new(false)),
            monitor_running: Arc::new(AtomicBool::new(true)),
            hook_handle: Arc::new(AtomicU64::new(0)),
            hook_tid: Arc::new(AtomicU32::new(0)),
            state: Arc::new(Mutex::new(HookMutableState::default())),
            on_profile_change: Arc::new(RwLock::new(None)),
        });

        let disc_cfg = Arc::clone(&engine.cfg);
        let disc_state = Arc::clone(&engine.state);
        kvm.set_on_disconnect(Arc::new(move || {
            if let Ok(mut c) = disc_cfg.write() {
                c.modules.device_switcher.active_device_index = 0;
            }
            if let Ok(mut st) = disc_state.lock() {
                st.current_device_selection = 0;
            }
        }));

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
                mon_engine.sync_game_cursor_for(&cur_proc, None);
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

    pub fn is_uipi_blocked(&self) -> bool {
        self.state.lock().map(|s| s.uipi_blocked).unwrap_or(false)
    }

    pub fn sync_kvm(&self) {
        if let Ok(c) = self.cfg.read() {
            self.kvm.sync_server(
                c.modules.device_switcher.enabled,
                c.kvm_listen_port(),
                c.modules.device_switcher.pairing_key.clone(),
                c.kvm_allowed_peers(),
            );
        }
    }

    pub fn sync_game_cursor(&self) {
        let cur_proc = self.get_active_process_name(None);
        self.sync_game_cursor_for(&cur_proc, None);
    }

    fn sync_game_cursor_for(&self, cur_proc: &str, pt_opt: Option<POINT>) {
        let state = self
            .cfg
            .read()
            .map(|c| build_game_cursor_state(&c, cur_proc, pt_opt))
            .unwrap_or_default();
        if state.visible {
            self.osd.update_game_cursor(state);
        } else {
            self.osd.hide_game_cursor();
        }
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
            let mut uipi_denied = false;
            let proc_name = if h_proc.is_null() {
                uipi_denied = GetLastError() == ERROR_ACCESS_DENIED;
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
                s.uipi_blocked = uipi_denied;
            }
            proc_name
        }
    }

    pub fn get_active_profile(&self, cur_proc: &str) -> Profile {
        let cfg = match self.cfg.read() {
            Ok(g) => g,
            Err(_) => return Profile::default(),
        };
        let win_title = foreground_window_title();
        match_profile_for_window(&cfg.profiles, cur_proc, &win_title)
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
        self.osd
            .show_toast("Microphone Toggled", "Sent universal meeting mic toggle", 1500);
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

    fn start_middle_switcher_timer(&self, f: &HookFlags) {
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
    }

    fn commit_device_switch(&self, sel_idx: usize, f: &HookFlags) {
        self.osd.hide_device_switcher();
        let target_opt = self.cfg.write().ok().and_then(|mut c| {
            c.modules.device_switcher.active_device_index = sel_idx;
            c.modules.device_switcher.devices.get(sel_idx).cloned()
        });
        if let Some(target) = target_opt {
            if target.is_local {
                self.kvm.disconnect_remote();
                if f.notify_device_switch {
                    self.osd.show_toast(
                        &format!("Active Device: {}", target.name),
                        "Controlling Local PC",
                        1500,
                    );
                }
            } else {
                let (remote_ip, t_port, t_name) =
                    (target.ip.clone(), target.port, target.name.clone());
                if f.notify_device_switch {
                    self.osd.show_toast(
                        &format!("Connecting to {}...", t_name),
                        &format!("IP: {}:{}", remote_ip, t_port),
                        1500,
                    );
                }
                let (osd_ok, osd_err) = (self.osd.clone(), self.osd.clone());
                let cfg_err = Arc::clone(&self.cfg);
                let st_err = Arc::clone(&self.state);
                let notify = f.notify_device_switch;
                self.kvm.connect_to_remote(
                    remote_ip,
                    t_port,
                    move |_| {
                        if notify {
                            osd_ok.show_toast(
                                &format!("Connected to {}", t_name),
                                "Remote KVM Active",
                                1500,
                            );
                        }
                    },
                    move |_, _| {
                        if let Ok(mut c) = cfg_err.write() {
                            c.modules.device_switcher.active_device_index = 0;
                        }
                        if let Ok(mut st) = st_err.lock() {
                            st.current_device_selection = 0;
                        }
                        if notify {
                            osd_err.show_toast(
                                "Remote Connection Failed",
                                "Falling back to Local PC",
                                1800,
                            );
                        }
                    },
                );
            }
        }
    }

    fn handle_middle_button(
        &self,
        wparam: u32,
        info: &MSLLHOOKSTRUCT,
        f: &HookFlags,
        active_prof: Option<&Profile>,
        kvm_remote_mode: bool,
    ) -> bool {
        let pt = info.pt;
        if wparam == WM_MBUTTONDOWN && !kvm_remote_mode {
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

        let m_action = if kvm_remote_mode {
            ""
        } else {
            active_prof
                .and_then(|p| p.buttons.get("Middle Button"))
                .map(String::as_str)
                .unwrap_or("")
        };
        let has_m_action = !kvm_remote_mode && f.smart_remap && is_active_action(m_action);

        if wparam == WM_MBUTTONDOWN {
            if !(has_m_action || f.dev_enabled || (!kvm_remote_mode && f.pin_enabled && is_point_on_caption(pt))) {
                return false;
            }
            self.start_middle_switcher_timer(f);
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
            self.commit_device_switch(sel_idx, f);
            return true;
        }

        if kvm_remote_mode {
            let _ = self.kvm.send_mouse_packet("MDOWN");
            let _ = self.kvm.send_mouse_packet("MUP");
            return true;
        }

        if f.pin_enabled && dur_ms < 350 && !has_m_action && is_point_on_caption(pt) {
            let root_hwnd = unsafe { GetAncestor(WindowFromPoint(pt), GA_ROOT) };
            if !root_hwnd.is_null() {
                self.toggle_always_on_top(root_hwnd);
                return true;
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
            let capture_x1 = btn_id == XBUTTON1_ID && should_intercept_xbutton1(f, active_prof);
            let capture_x2 = btn_id == XBUTTON2_ID && should_intercept_xbutton2(f, active_prof);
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
                    let act = act_name.to_string();
                    thread::sleep(Duration::from_millis(45));
                    execute_action_async("Copy (Ctrl+C)");
                    thread::sleep(Duration::from_millis(120));
                    let formatted = format_clipboard_with_ai_prompt(ai_instruction_prefix(&act));
                    let sub = if formatted {
                        "Prompt + selection ready on clipboard"
                    } else {
                        "Copied selection to clipboard"
                    };
                    osd_ai.show_toast(&format!("AI: {}", act), sub, 1600);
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
                        thread::spawn(move || {
                            thread::sleep(Duration::from_millis(325));
                            let still_single = st_arc
                                .lock()
                                .map(|st| st.button5_tap_seq == tap_seq)
                                .unwrap_or(false);
                            if still_single {
                                let tap = prof.buttons.get("Button 5 (Side Up)").map(String::as_str).unwrap_or("");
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
        let win_title = if is_move { String::new() } else { foreground_window_title() };
        let (f, active_prof, cursor_state_opt) = {
            let cfg = match self.cfg.read() {
                Ok(g) => g,
                Err(_) => return false,
            };
            let bypassed = is_proc_bypassed(&cfg, &cur_proc);
            let prof = (!bypassed && !is_move)
                .then(|| match_profile_for_window(&cfg.profiles, &cur_proc, &win_title));
            let gc_opt = if is_move && should_show_game_cursor(&cfg, bypassed) {
                Some(build_game_cursor_state(&cfg, &cur_proc, Some(pt)))
            } else {
                None
            };
            (HookFlags::from_config(bypassed, &cfg), prof, gc_opt)
        };

        if is_move {
            if let Some(gc_state) = cursor_state_opt {
                self.osd.update_game_cursor(gc_state);
            } else {
                self.osd.hide_game_cursor();
            }
        }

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
            if matches!(wparam, WM_MBUTTONDOWN | WM_MBUTTONUP)
                || (wparam == WM_MOUSEWHEEL && self.state.lock().map(|s| s.mbutton_is_held).unwrap_or(false))
            {
                if self.handle_middle_button(wparam, info, &f, None, true) {
                    return true;
                }
            }
            if matches!(wparam, WM_XBUTTONDOWN | WM_XBUTTONUP) {
                let btn_id = (info.mouseData >> 16) as u16;
                let pkt = match (wparam, btn_id) {
                    (WM_XBUTTONDOWN, XBUTTON1_ID) => Some("X1DOWN"),
                    (WM_XBUTTONUP, XBUTTON1_ID) => Some("X1UP"),
                    (WM_XBUTTONDOWN, XBUTTON2_ID) => Some("X2DOWN"),
                    (WM_XBUTTONUP, XBUTTON2_ID) => Some("X2UP"),
                    _ => None,
                };
                if let Some(p) = pkt {
                    self.kvm.send_mouse_packet(p);
                }
                return true;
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

        // Single lock on WM_MOUSEMOVE for Shake-to-Find, Anywhere Drag/Resize snapshot, and 360° Canvas Pan
        if is_move {
            let now = Instant::now();
            let (trigger_spot, op_info, pan_delta) = self
                .state
                .lock()
                .map(|mut st| {
                    let spot = f.shake_spotlight && st.detect_shake(pt.x, pt.y, now, f.shake_threshold_px);
                    let op = if f.anywhere_drag {
                        st.alt_win_op
                            .as_ref()
                            .map(|o| (o.is_resize, o.hwnd, o.start_pt, o.orig_rect))
                    } else {
                        None
                    };
                    let pan = if f.canvas_pan {
                        st.xbutton1_down_time.and_then(|_| {
                            let (dx, dy) = (pt.x - st.pan_start_pt.0, pt.y - st.pan_start_pt.1);
                            let threshold = if st.is_canvas_panning { 1 } else { 6 };
                            (dx.abs() >= threshold || dy.abs() >= threshold).then(|| {
                                st.is_canvas_panning = true;
                                (dx, dy)
                            })
                        })
                    } else {
                        None
                    };
                    (spot, op, pan)
                })
                .unwrap_or((false, None, None));

            if trigger_spot {
                self.osd.show_shake_spotlight(pt.x, pt.y);
            }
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
            if let Some((dx, dy)) = pan_delta {
                if dx != 0 {
                    send_mouse_input(MOUSEEVENTF_HWHEEL, (-dx * 6) as u32);
                }
                if dy != 0 {
                    send_mouse_input(MOUSEEVENTF_WHEEL, (dy * 6) as u32);
                }
                return true;
            }
            return false;
        }

        // Anywhere Window Drag & Resize button down/up (Alt + Left/Right Click)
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

        // 4. Taskbar Hover Volume
        if wparam == WM_MOUSEWHEEL && f.taskbar_vol && is_point_on_taskbar(pt) {
            let vk = if wheel_delta(info) > 0 { VK_VOLUME_UP } else { VK_VOLUME_DOWN } as u8;
            let count = f.vol_step.clamp(1, 10) as usize;
            let mut batch = Vec::with_capacity(count);
            for _ in 0..count {
                batch.push(vk);
            }
            for &k in &batch {
                send_key_batch(&[k]);
            }
            return true;
        }

        // 5. Middle Button (Device Switcher, Mic Mute, Teleport, Pin on Top)
        if self.handle_middle_button(wparam, info, &f, active_prof.as_ref(), false) {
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
                send_mouse_input(MOUSEEVENTF_WHEEL, (-delta) as u32);
                return true;
            }
        } else if wparam == WM_MOUSEHWHEEL && f.smooth_reverse {
            let delta = wheel_delta(info) as i32;
            send_mouse_input(MOUSEEVENTF_HWHEEL, (-delta) as u32);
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

#[inline]
fn is_proc_bypassed(cfg: &AppConfig, cur_proc: &str) -> bool {
    cfg.general.game_auto_bypass
        && cfg
            .general
            .game_blacklist
            .iter()
            .any(|g| g.eq_ignore_ascii_case(cur_proc))
}

#[inline]
fn should_show_game_cursor(cfg: &AppConfig, bypassed: bool) -> bool {
    let gc = &cfg.modules.game_cursor;
    gc.enabled && (gc.always_on || bypassed)
}

fn active_monitor_center(ref_pt: Option<POINT>) -> (i32, i32) {
    unsafe {
        let pt = match ref_pt {
            Some(p) => p,
            None => {
                let mut cur: POINT = std::mem::zeroed();
                GetCursorPos(&mut cur);
                cur
            }
        };
        let hmon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        if !hmon.is_null() {
            let mut mi: MONITORINFO = std::mem::zeroed();
            mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(hmon, &mut mi) != 0 {
                return (
                    (mi.rcMonitor.left + mi.rcMonitor.right) / 2,
                    (mi.rcMonitor.top + mi.rcMonitor.bottom) / 2,
                );
            }
        }
        (GetSystemMetrics(SM_CXSCREEN) / 2, GetSystemMetrics(SM_CYSCREEN) / 2)
    }
}

fn build_game_cursor_state(cfg: &AppConfig, cur_proc: &str, pt_opt: Option<POINT>) -> GameCursorState {
    let bypassed = is_proc_bypassed(cfg, cur_proc);
    if !should_show_game_cursor(cfg, bypassed) {
        return GameCursorState::default();
    }
    let gc = &cfg.modules.game_cursor;
    let (x, y) = if gc.position_mode == "center" {
        active_monitor_center(pt_opt)
    } else if let Some(p) = pt_opt {
        (p.x, p.y)
    } else {
        let mut p: POINT = unsafe { std::mem::zeroed() };
        unsafe {
            GetCursorPos(&mut p);
        }
        (p.x, p.y)
    };
    GameCursorState {
        visible: true,
        x,
        y,
        model: gc.model.clone(),
        color_rgb: game_cursor_color_hex(&gc.color_name),
        size_px: gc.size_px.clamp(16, 64),
    }
}

#[inline]
fn has_active_key(prof: &Profile, key: &str) -> bool {
    prof.buttons
        .get(key)
        .map(String::as_str)
        .is_some_and(is_active_action)
}

#[inline]
fn should_intercept_xbutton1(f: &HookFlags, prof: Option<&Profile>) -> bool {
    f.canvas_pan
        || (f.smart_remap
            && prof.is_some_and(|p| {
                has_active_key(p, "Button 4 (Side Down)") || has_active_key(p, "Button 4 (Long Press)")
            }))
}

#[inline]
fn should_intercept_xbutton2(f: &HookFlags, prof: Option<&Profile>) -> bool {
    f.ai_ring
        || (f.smart_remap
            && prof.is_some_and(|p| {
                has_active_key(p, "Button 5 (Side Up)") || has_active_key(p, "Button 5 (Long Press)")
            }))
}

fn foreground_window_title() -> String {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return String::new();
        }
        let mut buf = [0u16; 256];
        let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) as usize;
        if len == 0 {
            String::new()
        } else {
            String::from_utf16_lossy(&buf[..len])
        }
    }
}

pub fn match_profile_for_window(profiles: &[Profile], cur_proc: &str, win_title: &str) -> Profile {
    let cur_low = cur_proc.trim().to_lowercase();
    let title_low = win_title.trim().to_lowercase();
    if !cur_low.is_empty() || !title_low.is_empty() {
        for p in profiles {
            for item in p.process.split(',') {
                let tok = item.trim();
                if let Some(tpat) = tok.strip_prefix("title:").or_else(|| tok.strip_prefix("TITLE:")) {
                    let needle = tpat.trim().to_lowercase();
                    if !needle.is_empty() && title_low.contains(&needle) {
                        return p.clone();
                    }
                } else if !cur_low.is_empty() && tok.eq_ignore_ascii_case(&cur_low) {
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

#[cfg(test)]
pub fn match_profile_for_process(profiles: &[Profile], cur_proc: &str) -> Profile {
    match_profile_for_window(profiles, cur_proc, "")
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
        assert!(!st.detect_shake(100, 100, t0, 80));
        assert!(!st.detect_shake(190, 100, t0 + Duration::from_millis(20), 80));
        assert!(!st.detect_shake(100, 100, t0 + Duration::from_millis(50), 80));
        assert!(!st.detect_shake(190, 100, t0 + Duration::from_millis(80), 80));
        assert!(st.detect_shake(100, 100, t0 + Duration::from_millis(110), 80));

        // 45px legs do not trigger at default 80px threshold, but do trigger at 40px
        let mut st2 = HookMutableState::default();
        assert!(!st2.detect_shake(100, 100, t0, 80));
        assert!(!st2.detect_shake(145, 100, t0 + Duration::from_millis(20), 80));
        assert!(!st2.detect_shake(100, 100, t0 + Duration::from_millis(40), 80));
        assert!(!st2.detect_shake(145, 100, t0 + Duration::from_millis(60), 80));
        assert!(!st2.detect_shake(100, 100, t0 + Duration::from_millis(80), 80));
    }

    #[test]
    fn test_window_title_profile_matching() {
        let mut profiles = default_profiles();
        profiles.insert(
            1,
            Profile {
                name: "Notion Web".into(),
                process: "title:Notion".into(),
                description: String::new(),
                buttons: crate::config::default_passthrough_buttons(),
            },
        );
        assert_eq!(
            match_profile_for_window(&profiles, "chrome.exe", "Roadmap - Notion").name,
            "Notion Web"
        );
        assert_eq!(
            match_profile_for_window(&profiles, "chrome.exe", "Google Search").name,
            "Web Browser & Research (Google Chrome)"
        );
    }

    #[test]
    fn test_xbutton_passthrough_and_kvm_middle_routing() {
        let mut cfg = AppConfig::default();
        cfg.modules.canvas_pan_360.enabled = false;
        cfg.modules.ai_action_ring.enabled = false;
        let flags = HookFlags::from_config(false, &cfg);

        // Explorer uses Default (Global), which has Long Press remaps on Button 4/5
        let global_prof = match_profile_for_process(&cfg.profiles, "explorer.exe");
        assert!(should_intercept_xbutton1(&flags, Some(&global_prof)));
        assert!(should_intercept_xbutton2(&flags, Some(&global_prof)));

        // A clean passthrough profile lets XButtons pass through natively for press-and-hold
        let passthrough_prof = Profile::default();
        assert!(!should_intercept_xbutton1(&flags, Some(&passthrough_prof)));
        assert!(!should_intercept_xbutton2(&flags, Some(&passthrough_prof)));

        // Enabling Canvas Pan or AI Ring enables interception as expected
        let mut flags_pan = flags;
        flags_pan.canvas_pan = true;
        assert!(should_intercept_xbutton1(&flags_pan, Some(&passthrough_prof)));

        // Verify short middle-click in KVM mode forwards MDOWN+MUP instead of local actions
        let srv = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = srv.local_addr().unwrap().port();
        let cmds = Arc::new(Mutex::new(Vec::<String>::new()));
        let c_srv = Arc::clone(&cmds);
        let srv_h = thread::spawn(move || {
            use std::io::{BufRead, BufReader};
            let (stream, _) = srv.accept().unwrap();
            let reader = BufReader::new(stream);
            for line in reader.lines().map_while(Result::ok) {
                let t = line.trim().to_string();
                if !t.is_empty() {
                    c_srv.lock().unwrap().push(t);
                }
            }
        });

        let osd = OSDManager::new();
        let eng = MouseHookEngine::new(Arc::new(RwLock::new(cfg.clone())), osd);
        let (tx, rx) = std::sync::mpsc::sync_channel::<bool>(1);
        eng.kvm.connect_to_remote(
            "127.0.0.1".into(),
            port,
            move |_| {
                let _ = tx.send(true);
            },
            |_, _| {},
        );
        assert!(rx.recv_timeout(Duration::from_secs(2)).unwrap());

        let mut info: MSLLHOOKSTRUCT = unsafe { std::mem::zeroed() };
        info.pt = POINT { x: 100, y: 100 };
        assert!(eng.handle_middle_button(WM_MBUTTONDOWN, &info, &flags, None, true));
        assert!(eng.handle_middle_button(WM_MBUTTONUP, &info, &flags, None, true));
        thread::sleep(Duration::from_millis(80));
        eng.stop();
        let _ = srv_h.join();

        assert_eq!(*cmds.lock().unwrap(), vec!["MDOWN".to_string(), "MUP".to_string()]);
    }

    #[test]
    fn test_game_cursor_overlay_visibility_and_modes() {
        let mut cfg = AppConfig::default();
        let pt = Some(POINT { x: 420, y: 310 });

        // Hidden for normal desktop apps by default
        let desktop = build_game_cursor_state(&cfg, "notepad.exe", pt);
        assert!(!desktop.visible);

        // Appears automatically for blacklisted games
        let game = build_game_cursor_state(&cfg, "VALORANT.EXE", pt);
        assert!(game.visible);
        assert_eq!(game.x, 420);
        assert_eq!(game.y, 310);
        assert_eq!(game.model, "Classic Arrow");

        // Appears on desktop when Always On is enabled
        cfg.modules.game_cursor.always_on = true;
        cfg.modules.game_cursor.model = "Precision Cross".into();
        let always = build_game_cursor_state(&cfg, "notepad.exe", pt);
        assert!(always.visible);
        assert_eq!(always.model, "Precision Cross");

        // Disabled suppresses both
        cfg.modules.game_cursor.enabled = false;
        assert!(!build_game_cursor_state(&cfg, "valorant.exe", pt).visible);
    }
}
