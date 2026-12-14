//! OmniMouse - Native Win32 On-Screen Display (OSD) Engine (100% Rust)
//! Sleek, zero-overhead layered topmost overlays:
//! 1. Status Toast Notification
//! 2. 3-Device Screen Switcher Capsule
//! 3. Logi AI Action Ring Palette
//! 4. Shake-to-Find Spotlight Ring

use crate::config::{to_wide, KvmDevice};
use super::gdiplus::{
    box_solid, create_ui_font, cursor_overlay_canvas, cursor_overlay_hotspot, draw_cursor_model,
    draw_text, fill_solid, lparam_pt, rc as gdi_rc, register_wnd_class, rgb_to_argb, Graphics,
};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, EndPaint, GetDC,
    GetMonitorInfoW, InvalidateRect, MonitorFromPoint, ReleaseDC, SelectObject, SetBkMode,
    AC_SRC_ALPHA, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, DT_CENTER,
    DT_END_ELLIPSIS, DT_LEFT, DT_SINGLELINE, DT_VCENTER, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    PAINTSTRUCT, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetCursorPos,
    GetForegroundWindow, GetSystemMetrics, KillTimer, PostMessageW, SetForegroundWindow,
    SetLayeredWindowAttributes, SetTimer, SetWindowPos, ShowWindow, UpdateLayeredWindow,
    HWND_TOPMOST, IDC_ARROW, IDC_HAND, LWA_ALPHA, LWA_COLORKEY, SM_CXSCREEN, SM_CYSCREEN,
    SWP_NOACTIVATE, SWP_NOSIZE, SWP_SHOWWINDOW, SW_HIDE, SW_SHOWNOACTIVATE, ULW_ALPHA,
    WM_ACTIVATE, WM_APP, WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_PAINT, WM_TIMER, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

unsafe fn active_monitor_work_area(ref_pt: Option<(i32, i32)>) -> RECT {
    let pt = match ref_pt {
        Some((x, y)) => POINT { x, y },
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
            return mi.rcWork;
        }
    }
    RECT {
        left: 0,
        top: 0,
        right: GetSystemMetrics(SM_CXSCREEN),
        bottom: GetSystemMetrics(SM_CYSCREEN),
    }
}

pub const WM_OSD_DISPATCH: u32 = WM_APP + 101;

const TIMER_TOAST_HIDE: usize = 501;
const TIMER_SPOTLIGHT_HIDE: usize = 502;

pub enum OsdCommand {
    ShowToast {
        title: String,
        subtitle: String,
        duration_ms: u32,
    },
    ShowDeviceSwitcher {
        devices: Vec<KvmDevice>,
        active_index: usize,
    },
    HideDeviceSwitcher,
    ShowAiRing {
        x: i32,
        y: i32,
        callback: Arc<dyn Fn(&str) + Send + Sync>,
    },
    ShowSpotlight {
        x: i32,
        y: i32,
    },
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct GameCursorState {
    pub visible: bool,
    pub x: i32,
    pub y: i32,
    pub model: String,
    pub color_rgb: u32,
    pub size_px: i32,
}

#[derive(Clone)]
pub struct OSDManager {
    queue: Arc<Mutex<VecDeque<OsdCommand>>>,
    host_hwnd: Arc<Mutex<usize>>,
    game_cursor: Arc<Mutex<GameCursorState>>,
    game_cursor_dirty: Arc<AtomicBool>,
    game_cursor_visible: Arc<AtomicBool>,
}

impl OSDManager {
    pub fn new() -> Self {
        Self {
            queue: Arc::new(Mutex::new(VecDeque::new())),
            host_hwnd: Arc::new(Mutex::new(0)),
            game_cursor: Arc::new(Mutex::new(GameCursorState::default())),
            game_cursor_dirty: Arc::new(AtomicBool::new(false)),
            game_cursor_visible: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn is_game_cursor_visible(&self) -> bool {
        self.game_cursor_visible.load(Ordering::Relaxed)
    }

    pub fn update_game_cursor(&self, next: GameCursorState) {
        let changed = self
            .game_cursor
            .lock()
            .map(|mut g| {
                if *g == next {
                    false
                } else {
                    *g = next.clone();
                    true
                }
            })
            .unwrap_or(false);
        if !changed {
            return;
        }
        self.game_cursor_visible.store(next.visible, Ordering::Relaxed);
        if !self.game_cursor_dirty.swap(true, Ordering::AcqRel) {
            if let Ok(g) = self.host_hwnd.lock() {
                if *g != 0 {
                    unsafe {
                        PostMessageW(*g as HWND, WM_OSD_DISPATCH, 0, 0);
                    }
                }
            }
        }
    }

    pub fn hide_game_cursor(&self) {
        if self.is_game_cursor_visible() {
            self.update_game_cursor(GameCursorState::default());
        }
    }

    pub fn bind_host_hwnd(&self, hwnd: HWND) {
        if let Ok(mut g) = self.host_hwnd.lock() {
            *g = hwnd as usize;
        }
        // Flush any queued commands (e.g. initial boot toast)
        unsafe {
            PostMessageW(hwnd, WM_OSD_DISPATCH, 0, 0);
        }
    }

    fn push(&self, cmd: OsdCommand) {
        if let Ok(mut q) = self.queue.lock() {
            q.push_back(cmd);
        }
        if let Ok(g) = self.host_hwnd.lock() {
            if *g != 0 {
                unsafe {
                    PostMessageW(*g as HWND, WM_OSD_DISPATCH, 0, 0);
                }
            }
        }
    }

    pub fn show_toast(&self, title: &str, subtitle: &str, duration_ms: u32) {
        self.push(OsdCommand::ShowToast {
            title: title.to_string(),
            subtitle: subtitle.to_string(),
            duration_ms,
        });
    }

    pub fn show_device_switcher(&self, devices: Vec<KvmDevice>, active_index: usize) {
        self.push(OsdCommand::ShowDeviceSwitcher {
            devices,
            active_index,
        });
    }

    pub fn hide_device_switcher(&self) {
        self.push(OsdCommand::HideDeviceSwitcher);
    }

    pub fn show_ai_ring(&self, x: i32, y: i32, callback: Arc<dyn Fn(&str) + Send + Sync>) {
        self.push(OsdCommand::ShowAiRing { x, y, callback });
    }

    pub fn show_shake_spotlight(&self, x: i32, y: i32) {
        self.push(OsdCommand::ShowSpotlight { x, y });
    }

    /// Called on the main UI thread when WM_OSD_DISPATCH arrives
    pub fn process_pending(&self) {
        let mut cmds = Vec::new();
        if let Ok(mut q) = self.queue.lock() {
            while let Some(c) = q.pop_front() {
                cmds.push(c);
            }
        }
        for cmd in cmds {
            let mut destroy_old_ai: Option<HWND> = None;
            let mut foreground_ai: Option<HWND> = None;
            OSD_STATE.with(|cell| {
                let mut st = cell.borrow_mut();
                st.ensure_classes();
                match cmd {
                    OsdCommand::ShowToast {
                        title,
                        subtitle,
                        duration_ms,
                    } => st.render_toast(title, subtitle, duration_ms),
                    OsdCommand::ShowDeviceSwitcher {
                        devices,
                        active_index,
                    } => st.render_device_switcher(devices, active_index),
                    OsdCommand::HideDeviceSwitcher => st.hide_device_switcher(),
                    OsdCommand::ShowAiRing { x, y, callback } => {
                        let (old_h, new_h) = st.render_ai_ring(x, y, callback);
                        destroy_old_ai = old_h;
                        foreground_ai = new_h;
                    }
                    OsdCommand::ShowSpotlight { x, y } => st.render_spotlight(x, y),
                }
            });
            unsafe {
                if let Some(old_h) = destroy_old_ai {
                    DestroyWindow(old_h);
                }
                if let Some(new_h) = foreground_ai {
                    SetForegroundWindow(new_h);
                }
            }
        }

        if self.game_cursor_dirty.swap(false, Ordering::AcqRel) {
            if let Ok(gcs) = self.game_cursor.lock().map(|g| g.clone()) {
                OSD_STATE.with(|cell| {
                    let mut st = cell.borrow_mut();
                    st.ensure_classes();
                    st.render_game_cursor(gcs);
                });
            }
        }
    }
}

struct AiActionItem {
    title: &'static str,
    subtitle: &'static str,
}

const AI_ACTIONS: &[AiActionItem] = &[
    AiActionItem {
        title: "Summarize Text",
        subtitle: "Ringkas poin-poin utama",
    },
    AiActionItem {
        title: "Polish & Rephrase",
        subtitle: "Perbaiki kalimat & nada",
    },
    AiActionItem {
        title: "Instant Translate",
        subtitle: "Terjemahkan bahasa",
    },
    AiActionItem {
        title: "Explain Code Logic",
        subtitle: "Jelaskan alur fungsi",
    },
];

#[derive(Default)]
struct OsdUiState {
    classes_registered: bool,
    toast_hwnd: HWND,
    toast_title: String,
    toast_sub: String,

    dev_hwnd: HWND,
    dev_list: Vec<KvmDevice>,
    dev_active: usize,

    ai_hwnd: HWND,
    ai_prev_fg: HWND,
    ai_hover: Option<usize>,
    ai_callback: Option<Arc<dyn Fn(&str) + Send + Sync>>,

    spot_hwnd: HWND,

    cursor_hwnd: HWND,
    cursor_state: GameCursorState,
}

thread_local! {
    static OSD_STATE: RefCell<OsdUiState> = RefCell::new(OsdUiState::default());
}

fn make_font(height: i32, bold: bool) -> windows_sys::Win32::Graphics::Gdi::HFONT {
    create_ui_font("Segoe UI", height, bold)
}

fn create_osd_popup(cls_name: &str, ex_flags: u32, x: i32, y: i32, w: i32, h: i32) -> HWND {
    let cls = to_wide(cls_name);
    unsafe {
        let hinst = GetModuleHandleW(std::ptr::null());
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED | ex_flags,
            cls.as_ptr(),
            std::ptr::null(),
            WS_POPUP,
            x,
            y,
            w,
            h,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinst,
            std::ptr::null(),
        )
    }
}

impl OsdUiState {
    fn ensure_classes(&mut self) {
        if self.classes_registered {
            return;
        }
        let classes: [(&str, unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT, _); 5] = [
            ("OmniMouseToastCls", toast_wnd_proc, IDC_ARROW),
            ("OmniMouseDevCls", dev_wnd_proc, IDC_ARROW),
            ("OmniMouseAiCls", ai_wnd_proc, IDC_HAND),
            ("OmniMouseSpotCls", spot_wnd_proc, IDC_ARROW),
            ("OmniMouseGameCursorCls", game_cursor_wnd_proc, IDC_ARROW),
        ];
        for (name, proc_fn, cursor) in classes {
            register_wnd_class(name, proc_fn, cursor);
        }
        self.classes_registered = true;
    }

    fn render_toast(&mut self, title: String, subtitle: String, duration_ms: u32) {
        self.toast_title = title;
        self.toast_sub = subtitle;

        unsafe {
            if self.toast_hwnd.is_null() {
                self.toast_hwnd = create_osd_popup(
                    "OmniMouseToastCls",
                    WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
                    0,
                    0,
                    320,
                    60,
                );
                SetLayeredWindowAttributes(self.toast_hwnd, 0, 240, LWA_ALPHA);
            }

            let max_chars = self
                .toast_title
                .chars()
                .count()
                .max(self.toast_sub.chars().count()) as i32;
            let w = (max_chars * 8 + 68).clamp(240, 480);
            let h = if self.toast_sub.is_empty() { 46 } else { 62 };
            let mon = active_monitor_work_area(None);
            let x = mon.left + ((mon.right - mon.left) - w) / 2;
            let y = mon.bottom - h - 48;

            SetWindowPos(self.toast_hwnd, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            InvalidateRect(self.toast_hwnd, std::ptr::null(), 1);
            KillTimer(self.toast_hwnd, TIMER_TOAST_HIDE);
            SetTimer(self.toast_hwnd, TIMER_TOAST_HIDE, duration_ms.max(400), None);
        }
    }

    fn render_device_switcher(&mut self, devices: Vec<KvmDevice>, active_index: usize) {
        self.dev_list = devices;
        self.dev_active = active_index;

        unsafe {
            if self.dev_hwnd.is_null() {
                self.dev_hwnd = create_osd_popup(
                    "OmniMouseDevCls",
                    WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
                    0,
                    0,
                    500,
                    104,
                );
                SetLayeredWindowAttributes(self.dev_hwnd, 0, 245, LWA_ALPHA);
            }

            let count = self.dev_list.len().max(1) as i32;
            let w = (count * 180 + 48).clamp(380, 720);
            let h = 104;
            let mon = active_monitor_work_area(None);
            let x = mon.left + ((mon.right - mon.left) - w) / 2;
            let y = mon.top + ((mon.bottom - mon.top) - h) / 2;

            SetWindowPos(self.dev_hwnd, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            InvalidateRect(self.dev_hwnd, std::ptr::null(), 1);
        }
    }

    fn hide_device_switcher(&mut self) {
        if !self.dev_hwnd.is_null() {
            unsafe {
                ShowWindow(self.dev_hwnd, SW_HIDE);
            }
        }
    }

    fn render_ai_ring(&mut self, x: i32, y: i32, callback: Arc<dyn Fn(&str) + Send + Sync>) -> (Option<HWND>, Option<HWND>) {
        self.ai_prev_fg = unsafe { GetForegroundWindow() };
        self.ai_callback = Some(callback);
        self.ai_hover = None;

        unsafe {
            let old = if !self.ai_hwnd.is_null() {
                let h = self.ai_hwnd;
                self.ai_hwnd = std::ptr::null_mut();
                Some(h)
            } else {
                None
            };
            let w = 236;
            let h = 36 + (AI_ACTIONS.len() as i32) * 48 + 10;
            let mon = active_monitor_work_area(Some((x, y)));
            let px = (x + 10).min(mon.right - w - 12).max(mon.left + 12);
            let py = (y + 10).min(mon.bottom - h - 12).max(mon.top + 12);

            let hwnd = create_osd_popup("OmniMouseAiCls", 0, px, py, w, h);
            self.ai_hwnd = hwnd;
            SetLayeredWindowAttributes(hwnd, 0, 245, LWA_ALPHA);
            SetWindowPos(hwnd, HWND_TOPMOST, px, py, w, h, SWP_SHOWWINDOW);
            (old, (!hwnd.is_null()).then_some(hwnd))
        }
    }

    fn render_spotlight(&mut self, x: i32, y: i32) {
        unsafe {
            let size = 120;
            if self.spot_hwnd.is_null() {
                self.spot_hwnd = create_osd_popup(
                    "OmniMouseSpotCls",
                    WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
                    0,
                    0,
                    size,
                    size,
                );
                SetLayeredWindowAttributes(self.spot_hwnd, 0x000000, 210, LWA_COLORKEY | LWA_ALPHA);
            }

            SetWindowPos(
                self.spot_hwnd,
                HWND_TOPMOST,
                x - size / 2,
                y - size / 2,
                size,
                size,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            ShowWindow(self.spot_hwnd, SW_SHOWNOACTIVATE);
            InvalidateRect(self.spot_hwnd, std::ptr::null(), 1);
            KillTimer(self.spot_hwnd, TIMER_SPOTLIGHT_HIDE);
            SetTimer(self.spot_hwnd, TIMER_SPOTLIGHT_HIDE, 850, None);
        }
    }

    fn render_game_cursor(&mut self, next: GameCursorState) {
        unsafe {
            if !next.visible {
                self.cursor_state.visible = false;
                if !self.cursor_hwnd.is_null() {
                    ShowWindow(self.cursor_hwnd, SW_HIDE);
                }
                return;
            }

            let canvas = cursor_overlay_canvas(next.size_px);
            let (hx, hy) = cursor_overlay_hotspot(&next.model, next.size_px);
            let wx = next.x - hx;
            let wy = next.y - hy;

            if self.cursor_hwnd.is_null() {
                self.cursor_hwnd = create_osd_popup(
                    "OmniMouseGameCursorCls",
                    WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
                    wx,
                    wy,
                    canvas,
                    canvas,
                );
            }

            let style_changed = !self.cursor_state.visible
                || self.cursor_state.model != next.model
                || self.cursor_state.color_rgb != next.color_rgb
                || self.cursor_state.size_px != next.size_px;
            self.cursor_state = next;

            if style_changed {
                let screen_dc = GetDC(std::ptr::null_mut());
                let mem_dc = CreateCompatibleDC(screen_dc);
                let mut bmi: BITMAPINFO = std::mem::zeroed();
                bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
                bmi.bmiHeader.biWidth = canvas;
                bmi.bmiHeader.biHeight = -canvas;
                bmi.bmiHeader.biPlanes = 1;
                bmi.bmiHeader.biBitCount = 32;
                bmi.bmiHeader.biCompression = BI_RGB;

                let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
                let hbm = CreateDIBSection(
                    screen_dc,
                    &bmi,
                    DIB_RGB_COLORS,
                    &mut bits,
                    std::ptr::null_mut(),
                    0,
                );
                if !hbm.is_null() && !bits.is_null() {
                    let px_count = (canvas * canvas) as usize;
                    std::ptr::write_bytes(bits as *mut u8, 0, px_count * 4);
                    let old_bmp = SelectObject(mem_dc, hbm);
                    if let Some(g) = Graphics::from_hdc(mem_dc) {
                        draw_cursor_model(
                            &g,
                            hx as f32,
                            hy as f32,
                            self.cursor_state.size_px as f32,
                            &self.cursor_state.model,
                            self.cursor_state.color_rgb,
                            false,
                        );
                    }
                    // Ensure premultiplied BGRA invariants (rgb <= alpha) for UpdateLayeredWindow
                    let px_slice = std::slice::from_raw_parts_mut(bits as *mut u32, px_count);
                    for p in px_slice {
                        let a = (*p >> 24) & 0xFF;
                        let r = ((*p >> 16) & 0xFF).min(a);
                        let g = ((*p >> 8) & 0xFF).min(a);
                        let b = (*p & 0xFF).min(a);
                        *p = (a << 24) | (r << 16) | (g << 8) | b;
                    }
                    let dst_pt = POINT { x: wx, y: wy };
                    let src_pt = POINT { x: 0, y: 0 };
                    let sz = SIZE { cx: canvas, cy: canvas };
                    let blend = BLENDFUNCTION {
                        BlendOp: 0, // AC_SRC_OVER
                        BlendFlags: 0,
                        SourceConstantAlpha: 255,
                        AlphaFormat: AC_SRC_ALPHA as u8,
                    };
                    UpdateLayeredWindow(
                        self.cursor_hwnd,
                        screen_dc,
                        &dst_pt,
                        &sz,
                        mem_dc,
                        &src_pt,
                        0,
                        &blend,
                        ULW_ALPHA,
                    );
                    SelectObject(mem_dc, old_bmp);
                    DeleteObject(hbm);
                }
                DeleteDC(mem_dc);
                ReleaseDC(std::ptr::null_mut(), screen_dc);
                SetWindowPos(
                    self.cursor_hwnd,
                    HWND_TOPMOST,
                    wx,
                    wy,
                    0,
                    0,
                    SWP_NOACTIVATE | SWP_NOSIZE | SWP_SHOWWINDOW,
                );
                ShowWindow(self.cursor_hwnd, SW_SHOWNOACTIVATE);
            } else {
                SetWindowPos(
                    self.cursor_hwnd,
                    HWND_TOPMOST,
                    wx,
                    wy,
                    0,
                    0,
                    SWP_NOACTIVATE | SWP_NOSIZE | SWP_SHOWWINDOW,
                );
            }
        }
    }
}

unsafe extern "system" fn toast_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TIMER if wparam == TIMER_TOAST_HIDE => {
            KillTimer(hwnd, TIMER_TOAST_HIDE);
            ShowWindow(hwnd, SW_HIDE);
            0
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut rc: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut rc);

            box_solid(hdc, rc, 0x12141A, 0x2B303C);
            fill_solid(hdc, gdi_rc(14, 12, 18, rc.bottom - 12), 0x2563EB);
            SetBkMode(hdc, TRANSPARENT as i32);

            let (title, sub) = OSD_STATE.with(|c| {
                let s = c.borrow();
                (s.toast_title.clone(), s.toast_sub.clone())
            });

            let f_title = make_font(15, true);
            let t_bottom = if sub.is_empty() { rc.bottom - 10 } else { 32 };
            draw_text(
                hdc,
                &title,
                gdi_rc(28, 10, rc.right - 14, t_bottom),
                f_title,
                0xFFFFFF,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
            DeleteObject(f_title);

            if !sub.is_empty() {
                let f_sub = make_font(12, false);
                draw_text(
                    hdc,
                    &sub,
                    gdi_rc(28, 32, rc.right - 14, rc.bottom - 8),
                    f_sub,
                    0x8E97A8,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                );
                DeleteObject(f_sub);
            }
            EndPaint(hwnd, &ps);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn dev_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut rc: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut rc);

            box_solid(hdc, rc, 0x0F1117, 0x282E3B);
            SetBkMode(hdc, TRANSPARENT as i32);

            let f_hdr = make_font(11, true);
            draw_text(
                hdc,
                "3-DEVICE SCREEN SWITCHER",
                gdi_rc(0, 12, rc.right, 30),
                f_hdr,
                0x828C9F,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            DeleteObject(f_hdr);

            let (devices, active_idx) = OSD_STATE.with(|c| {
                let s = c.borrow();
                (s.dev_list.clone(), s.dev_active)
            });

            if !devices.is_empty() {
                let gap = 12;
                let pad_x = 20;
                let n = devices.len() as i32;
                let card_w = (rc.right - pad_x * 2 - gap * (n - 1)) / n;
                let f_card = make_font(13, true);
                let f_norm = make_font(13, false);

                for (i, dev) in devices.iter().enumerate() {
                    let is_cur = i == active_idx;
                    let x0 = pad_x + (i as i32) * (card_w + gap);
                    let c_rc = gdi_rc(x0, 38, x0 + card_w, rc.bottom - 18);
                    box_solid(
                        hdc,
                        c_rc,
                        if is_cur { 0x2563EB } else { 0x171A23 },
                        if is_cur { 0x60A5FA } else { 0x363E4F },
                    );
                    let label = if is_cur {
                        format!("[{}] {}  ACTIVE", dev.id, dev.name)
                    } else {
                        format!("[{}] {}", dev.id, dev.name)
                    };
                    draw_text(
                        hdc,
                        &label,
                        c_rc,
                        if is_cur { f_card } else { f_norm },
                        0xFFFFFF,
                        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                    );
                }
                DeleteObject(f_card);
                DeleteObject(f_norm);
            }

            EndPaint(hwnd, &ps);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn ai_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ACTIVATE => {
            if (wparam & 0xFFFF) == 0 {
                ShowWindow(hwnd, SW_HIDE);
            }
            0
        }
        WM_MOUSEMOVE => {
            let y = lparam_pt(lparam).1;
            let idx = (y >= 32)
                .then(|| ((y - 32) / 48) as usize)
                .filter(|&i| i < AI_ACTIONS.len());
            let changed = OSD_STATE.with(|c| {
                let mut s = c.borrow_mut();
                if s.ai_hover != idx {
                    s.ai_hover = idx;
                    true
                } else {
                    false
                }
            });
            if changed {
                InvalidateRect(hwnd, std::ptr::null(), 0);
            }
            0
        }
        WM_LBUTTONDOWN => {
            let y = lparam_pt(lparam).1;
            if y >= 32 {
                let i = ((y - 32) / 48) as usize;
                if i < AI_ACTIONS.len() {
                    let title = AI_ACTIONS[i].title;
                    let (cb, prev_fg) = OSD_STATE.with(|c| {
                        let mut s = c.borrow_mut();
                        (s.ai_callback.clone(), std::mem::replace(&mut s.ai_prev_fg, std::ptr::null_mut()))
                    });
                    ShowWindow(hwnd, SW_HIDE);
                    if !prev_fg.is_null() && prev_fg != hwnd {
                        SetForegroundWindow(prev_fg);
                    }
                    if let Some(f) = cb {
                        std::thread::spawn(move || f(title));
                    }
                }
            }
            0
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut rc: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut rc);

            box_solid(hdc, rc, 0x131620, 0x2B3242);
            SetBkMode(hdc, TRANSPARENT as i32);

            let f_hdr = make_font(11, true);
            draw_text(
                hdc,
                "LOGI AI PROMPT RING",
                gdi_rc(12, 8, rc.right - 12, 28),
                f_hdr,
                0x8A94A4,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );
            DeleteObject(f_hdr);

            let hover = OSD_STATE.with(|c| c.borrow().ai_hover);
            let f_title = make_font(13, true);
            let f_sub = make_font(11, false);

            for (i, item) in AI_ACTIONS.iter().enumerate() {
                let top = 32 + (i as i32) * 48;
                let item_rc = gdi_rc(10, top, rc.right - 10, top + 42);
                let is_hov = hover == Some(i);
                fill_solid(hdc, item_rc, if is_hov { 0x2563EB } else { 0x1A1E2C });
                draw_text(
                    hdc,
                    item.title,
                    gdi_rc(item_rc.left + 10, item_rc.top + 4, item_rc.right - 8, item_rc.top + 22),
                    f_title,
                    0xFFFFFF,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );
                draw_text(
                    hdc,
                    item.subtitle,
                    gdi_rc(item_rc.left + 10, item_rc.top + 22, item_rc.right - 8, item_rc.bottom - 2),
                    f_sub,
                    if is_hov { 0xE0ECFF } else { 0x8E97A8 },
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );
            }

            DeleteObject(f_title);
            DeleteObject(f_sub);
            EndPaint(hwnd, &ps);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn spot_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TIMER if wparam == TIMER_SPOTLIGHT_HIDE => {
            KillTimer(hwnd, TIMER_SPOTLIGHT_HIDE);
            ShowWindow(hwnd, SW_HIDE);
            0
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut rc: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut rc);

            // Black background is color-keyed transparent
            fill_solid(hdc, rc, 0x000000);
            if let Some(g) = Graphics::from_hdc(hdc) {
                g.draw_ellipse(10.0, 10.0, 100.0, 100.0, rgb_to_argb(0x2563EB), 3.0);
                g.draw_ellipse(30.0, 30.0, 60.0, 60.0, rgb_to_argb(0x60A5FA), 2.0);
                g.fill_ellipse(54.0, 54.0, 12.0, 12.0, rgb_to_argb(0xFFFFFF));
            }
            EndPaint(hwnd, &ps);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn game_cursor_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    DefWindowProcW(hwnd, msg, wparam, lparam)
}
