//! OmniMouse Studio — Modern Native Rust GUI (Apple & macOS Sequoia Dark Design System)
//! 100% Pure Win32 + GDI/GDI+ double-buffered rendering:
//! - Exact macOS Sequoia Solid Dark palette (Zero Glass, Zero AI Slop)
//! - Crisp Per-Monitor V2 HiDPI typography & anti-aliased GDI+ AppleToggles
//! - Native Windows 11 DWM immersive dark titlebar & rounded corners
//! - Ultra-low RAM footprint (< 3 MB active, < 0.8 MB in tray)

use crate::config::{
    button_type_badge, compress_process_memory, default_passthrough_buttons, game_cursor_color_hex,
    game_cursor_size_label, is_valid_custom_keystroke, save_config, to_wide, AppConfig, Profile,
    ACTION_PRESETS, BUTTON_KEYS, DEVICE_HOLD_MAX_MS, DEVICE_HOLD_MIN_MS, DEVICE_SLOTS,
    FEATURE_SPECS, GAME_CURSOR_COLORS, GAME_CURSOR_MODELS, GAME_CURSOR_SIZES, SCROLL_INERTIA_MAX,
    SCROLL_INERTIA_MIN,
};
use super::gdiplus::{
    box_solid, create_ui_font, draw_cursor_model, draw_text, fill_solid, frame_solid,
    hex_to_colorref, lparam_pt, rc, register_wnd_class, rgb_to_argb, with_double_buffer, Graphics,
};
use super::hook::{capitalize_first, MouseHookEngine};
use crate::network_kvm::{
    discover_peers, get_hostname, get_local_ips, ping_target, DiscoveredPeer, KVM_DEFAULT_PORT,
};
use super::osd::{OSDManager, WM_OSD_DISPATCH};
use super::tray::{load_app_hicon, TrayIcon, ID_TRAY_QUIT, ID_TRAY_SHOW, WM_TRAY_ICON};

use std::cell::RefCell;
use std::sync::{Arc, RwLock};
use std::thread;
use std::time::Duration;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, ClientToScreen, CreateSolidBrush, DeleteObject, EndPaint, GetDC, GetDeviceCaps,
    GetMonitorInfoW, GetTextExtentPoint32W, InvalidateRect, MonitorFromWindow, ReleaseDC,
    SelectObject, SetBkColor, SetBkMode, SetTextColor, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT,
    DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK, HBRUSH, HDC, HFONT, LOGPIXELSX, MONITORINFO,
    MONITOR_DEFAULTTONEAREST, PAINTSTRUCT, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, GetKeyState, ReleaseCapture, SetCapture, SetFocus, TrackMouseEvent, TME_LEAVE,
    TRACKMOUSEEVENT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyWindow, DispatchMessageW, GetClientRect,
    GetMessageW, GetSystemMetrics, GetWindowRect, GetWindowTextLengthW, GetWindowTextW,
    IsDialogMessageW, KillTimer, LoadCursorW, MessageBoxW, MoveWindow, PostMessageW,
    PostQuitMessage, SendMessageW, SetCursor, SetForegroundWindow, SetTimer, SetWindowPos,
    SetWindowTextW, ShowWindow, TranslateMessage, CW_USEDEFAULT, ES_AUTOHSCROLL, ES_MULTILINE,
    ES_NUMBER, ES_WANTRETURN, HICON, HWND_TOPMOST, IDC_ARROW, IDC_HAND, IDYES,
    MB_ICONINFORMATION, MB_ICONQUESTION, MB_ICONWARNING, MB_OK, MB_YESNO, MINMAXINFO, MSG,
    SM_CXSCREEN, SM_CYSCREEN, SWP_SHOWWINDOW, SW_HIDE, SW_RESTORE, SW_SHOW, WM_ACTIVATE, WM_APP,
    WM_CLOSE, WM_COMMAND, WM_CTLCOLOREDIT, WM_DESTROY, WM_ERASEBKGND, WM_GETMINMAXINFO,
    WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT,
    WM_RBUTTONUP, WM_SETFONT, WM_SETICON, WM_SIZE, WM_TIMER, WS_CHILD, WS_CLIPCHILDREN,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_OVERLAPPEDWINDOW, WS_POPUP, WS_TABSTOP, WS_VISIBLE,
    WS_VSCROLL,
};

const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_CAPTURECHANGED: u32 = 0x0215;
const WM_KEYDOWN: u32 = 0x0100;
const WM_DPICHANGED: u32 = 0x02E0;
const VK_RETURN_KEY: usize = 0x0D;
const VK_ESCAPE_KEY: usize = 0x1B;

// =============================================================================
// DESIGN SYSTEM TOKENS (macOS Sequoia Dark Mode - Solid & Opaque, Zero Glass)
// =============================================================================
const HEX_BG_WINDOW: u32 = 0x1A1A1D;
const HEX_BG_SIDEBAR: u32 = 0x141416;
const HEX_BG_SIDEBAR_ACTIVE: u32 = 0x222226;
const HEX_BG_SIDEBAR_HOVER: u32 = 0x1B1B1F;
const HEX_BG_CARD: u32 = 0x222226;
const HEX_BG_CARD_ROW: u32 = 0x26262B;
const HEX_BG_CARD_ROW_HOVER: u32 = 0x2D2D33;
const HEX_BG_INPUT: u32 = 0x161619;
const HEX_BG_DROPDOWN_MENU: u32 = 0x1F1F24;

const HEX_BORDER_SUBTLE: u32 = 0x28282E;
const HEX_BORDER_CARD: u32 = 0x303036;
const HEX_BORDER_FOCUS: u32 = 0x0A84FF;

const HEX_TEXT_PRIMARY: u32 = 0xFFFFFF;
const HEX_TEXT_SECONDARY: u32 = 0x8E8E93;
const HEX_TEXT_MUTED: u32 = 0x636366;
const HEX_ACCENT_BLUE: u32 = 0x0A84FF;
const HEX_ACCENT_BLUE_HOVER: u32 = 0x0071E3;
const HEX_ACCENT_GREEN: u32 = 0x30D158;
const HEX_ACCENT_RED: u32 = 0xFF453A;
const HEX_TOGGLE_OFF: u32 = 0x39393D;

// Custom App Messages
const WM_PROFILE_AUTO_UPDATE: u32 = WM_APP + 102;
const WM_PING_RESULT: u32 = WM_APP + 103;
const WM_DISCOVER_DONE: u32 = WM_APP + 104;

// Timers
const TIMER_TELEMETRY: usize = 101;
const TIMER_SAVE_FLASH: usize = 102;

// Native Edit Control IDs
const ID_EDIT_DEV_NAME_BASE: isize = 2001; // 2001, 2002, 2003
const ID_EDIT_DEV_IP_BASE: isize = 2011; // 2011, 2012, 2013
const ID_EDIT_BLACKLIST: isize = 2020;
const ID_EDIT_DEV_PORT_BASE: isize = 2031; // 2031, 2032, 2033
const ID_EDIT_PAIRING_KEY: isize = 2040;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GeneralToggleKind {
    StartWithWindows,
    MinimizeToTray,
    NotifyDeviceSwitch,
    GameAutoBypass,
    WindowResize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TabId {
    Remap,
    Features,
    Scroll,
    Devices,
    Games,
}

const TABS: &[(TabId, &str, &str)] = &[
    (TabId::Remap, "Buttons & Remap", "⌘"),
    (TabId::Features, "Core Superpowers", "✦"),
    (TabId::Scroll, "Scroll Physics", "≋"),
    (TabId::Devices, "Cross-Device KVM", "☍"),
    (TabId::Games, "Game Bypass", "⛊"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
enum HitTarget {
    NavTab(TabId),
    AutoFollowBtn,
    ProfileDropdown,
    NewProfileBtn,
    EditProfileBtn,
    DeleteProfileBtn,
    ButtonDropdown(usize),
    ResetDefaultsBtn,
    ApplyRemapBtn,
    FeatureToggle(usize),
    GeneralToggle(GeneralToggleKind),
    SmartHoldStep(i64),
    VolStep(i32),
    ShakeStep(i32),
    ScrollFreeSpinToggle,
    ScrollReverseToggle,
    ScrollInertiaSlider,
    SaveScrollBtn,
    AutoDetectBtn,
    PingBtn(usize),
    DeviceHoldSlider,
    SaveDevicesBtn,
    GameCursorToggle,
    GameCursorScopeDropdown,
    GameCursorPosDropdown,
    GameCursorModelDropdown,
    GameCursorColorDropdown,
    GameCursorSizeDropdown,
    SaveGamesBtn,
}

#[derive(Clone)]
struct HitRegion {
    rect: RECT,
    target: HitTarget,
}

#[derive(Clone)]
struct RowHoverRegion {
    rect: RECT,
    id: usize,
}

struct FontPack {
    app_title: HFONT,
    page_title: HFONT,
    card_title: HFONT,
    nav: HFONT,
    nav_bold: HFONT,
    glyph: HFONT,
    label_bold: HFONT,
    label: HFONT,
    desc: HFONT,
    caption: HFONT,
    badge_small: HFONT,
    code: HFONT,
}

impl FontPack {
    fn new(scale: f32) -> Self {
        let mk = |face: &str, pt: f32, bold: bool| {
            create_ui_font(face, (pt * 1.333 * scale).round() as i32, bold)
        };
        let title_face = "Segoe UI Variable Display";
        let text_face = "Segoe UI Variable Text";
        Self {
            app_title: mk(title_face, 14.0, true),
            page_title: mk(title_face, 15.0, true),
            card_title: mk(title_face, 9.0, true),
            nav: mk(text_face, 9.5, false),
            nav_bold: mk(text_face, 9.5, true),
            glyph: mk("Segoe UI Symbol", 11.0, false),
            label_bold: mk(text_face, 9.5, true),
            label: mk(text_face, 9.5, false),
            desc: mk(text_face, 8.5, false),
            caption: mk(text_face, 8.5, false),
            badge_small: mk(text_face, 7.5, true),
            code: mk("Consolas", 8.5, false),
        }
    }
}

impl Drop for FontPack {
    fn drop(&mut self) {
        unsafe {
            for f in [
                self.app_title,
                self.page_title,
                self.card_title,
                self.nav,
                self.nav_bold,
                self.glyph,
                self.label_bold,
                self.label,
                self.desc,
                self.caption,
                self.badge_small,
                self.code,
            ] {
                if !f.is_null() {
                    DeleteObject(f);
                }
            }
        }
    }
}

pub fn get_dpi_scale() -> f32 {
    unsafe {
        let hdc = GetDC(std::ptr::null_mut());
        if hdc.is_null() {
            return 1.0;
        }
        let dpi = GetDeviceCaps(hdc, LOGPIXELSX as i32);
        ReleaseDC(std::ptr::null_mut(), hdc);
        (dpi as f32 / 96.0).max(1.0)
    }
}

pub fn apply_windows_dark_titlebar(hwnd: HWND) {
    unsafe {
        for (attr, val) in [
            (DWMWA_USE_IMMERSIVE_DARK_MODE as u32, 1i32),
            (DWMWA_WINDOW_CORNER_PREFERENCE as u32, 2i32), // DWMWCP_ROUND
        ] {
            DwmSetWindowAttribute(
                hwnd,
                attr,
                &val as *const i32 as *const _,
                std::mem::size_of::<i32>() as u32,
            );
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ActiveSlider {
    None,
    ScrollInertia,
    DeviceHold,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PingState {
    Idle,
    Pinging,
    Online,
    Offline,
}

struct PendingProfileUpdate {
    profile_name: String,
    proc_name: String,
}

struct AppUiState {
    hwnd: HWND,
    scale: f32,
    fonts: FontPack,
    brush_input: HBRUSH,

    cfg: Arc<RwLock<AppConfig>>,
    hook: Arc<MouseHookEngine>,
    osd: OSDManager,
    tray: Option<TrayIcon>,
    big_icon: HICON,
    big_icon_owned: bool,

    active_tab: TabId,
    selected_profile_idx: usize,
    button_selections: Vec<String>,
    remap_dirty: bool,
    auto_follow_app: bool,
    live_proc_name: String,

    // Scroll Physics working value
    scroll_inertia: f64,
    wheel_accum: i32,

    // Devices tab state
    local_hostname: String,
    local_primary_ip: String,
    device_hold_ms: u64,
    ping_states: [PingState; DEVICE_SLOTS],
    is_scanning: bool,
    devices_dirty: bool,
    games_dirty: bool,
    edit_dev_names: [HWND; DEVICE_SLOTS],
    edit_dev_ips: [HWND; DEVICE_SLOTS],
    edit_dev_ports: [HWND; DEVICE_SLOTS],
    edit_pairing_key: HWND,

    // Games tab state
    edit_blacklist: HWND,

    // Scrolling & Hit-testing
    scroll_y: i32,
    content_height: i32,
    viewport_height: i32,
    hits: Vec<HitRegion>,
    row_hovers: Vec<RowHoverRegion>,
    hovered_target: Option<HitTarget>,
    hovered_row_id: Option<usize>,
    tracking_mouse: bool,

    // Slider dragging
    dragging_slider: ActiveSlider,
    slider_track_rect: RECT,

    // Save button flash state ("✓ Saved")
    save_flash_tab: Option<TabId>,

    // Cross-thread incoming updates
    pending_profile: Arc<std::sync::Mutex<Option<PendingProfileUpdate>>>,
    pending_pings: Arc<std::sync::Mutex<Vec<(usize, bool)>>>,
    pending_discover: Arc<std::sync::Mutex<Option<Vec<DiscoveredPeer>>>>,
}

thread_local! {
    static APP_STATE: RefCell<Option<AppUiState>> = const { RefCell::new(None) };
    static DROPDOWN_STATE: RefCell<Option<DropdownPopupState>> = const { RefCell::new(None) };
    static DIALOG_STATE: RefCell<Option<ModalDialogState>> = const { RefCell::new(None) };
}

fn with_app<R>(f: impl FnOnce(&mut AppUiState) -> R) -> Option<R> {
    APP_STATE.with(|c| c.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(f)))
}

fn with_dropdown<R>(f: impl FnOnce(&mut DropdownPopupState) -> R) -> Option<R> {
    DROPDOWN_STATE.with(|c| c.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(f)))
}

fn with_dialog<R>(f: impl FnOnce(&mut ModalDialogState) -> R) -> Option<R> {
    DIALOG_STATE.with(|c| c.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(f)))
}

impl AppUiState {
    fn s(&self, v: i32) -> i32 {
        (v as f32 * self.scale).round() as i32
    }

    fn invalidate(&self) {
        unsafe {
            InvalidateRect(self.hwnd, std::ptr::null(), 0);
        }
    }

    fn sync_profile_buttons_from_cfg(&mut self) {
        if let Ok(c) = self.cfg.read() {
            if self.selected_profile_idx >= c.profiles.len() {
                self.selected_profile_idx = 0;
            }
            if let Some(prof) = c.profiles.get(self.selected_profile_idx) {
                self.button_selections = BUTTON_KEYS
                    .iter()
                    .map(|k| {
                        prof.buttons
                            .get(*k)
                            .cloned()
                            .unwrap_or_else(|| ACTION_PRESETS[0].to_string())
                    })
                    .collect();
            }
        }
        self.remap_dirty = false;
    }

    fn sync_native_edits_from_cfg(&mut self) {
        if let Ok(c) = self.cfg.read() {
            for i in 0..DEVICE_SLOTS {
                if let Some(dev) = c.modules.device_switcher.devices.get(i) {
                    let wn = to_wide(&dev.name);
                    let wip = to_wide(&dev.ip);
                    let wport = to_wide(&dev.port.to_string());
                    unsafe {
                        if !self.edit_dev_names[i].is_null() {
                            SetWindowTextW(self.edit_dev_names[i], wn.as_ptr());
                        }
                        if !self.edit_dev_ips[i].is_null() {
                            SetWindowTextW(self.edit_dev_ips[i], wip.as_ptr());
                        }
                        if !self.edit_dev_ports[i].is_null() {
                            SetWindowTextW(self.edit_dev_ports[i], wport.as_ptr());
                        }
                    }
                }
            }
            let wpk = to_wide(&c.modules.device_switcher.pairing_key);
            let wb = to_wide(&c.general.game_blacklist.join("\r\n"));
            unsafe {
                if !self.edit_pairing_key.is_null() {
                    SetWindowTextW(self.edit_pairing_key, wpk.as_ptr());
                }
                if !self.edit_blacklist.is_null() {
                    SetWindowTextW(self.edit_blacklist, wb.as_ptr());
                }
            }
            self.scroll_inertia = c.modules.smooth_scroll.inertia_factor;
            self.device_hold_ms = c.modules.device_switcher.hold_threshold_ms;
            self.devices_dirty = false;
            self.games_dirty = false;
        }
    }

    fn hide_all_native_edits(&self) {
        unsafe {
            for h in self
                .edit_dev_names
                .iter()
                .chain(self.edit_dev_ips.iter())
                .chain(self.edit_dev_ports.iter())
                .chain(std::iter::once(&self.edit_pairing_key))
                .chain(std::iter::once(&self.edit_blacklist))
            {
                if !h.is_null() {
                    ShowWindow(*h, SW_HIDE);
                }
            }
        }
    }

    fn switch_tab(&mut self, tab: TabId) {
        if self.active_tab == tab {
            return;
        }
        self.active_tab = tab;
        self.scroll_y = 0;
        self.wheel_accum = 0;
        self.hovered_target = None;
        self.hovered_row_id = None;
        self.save_flash_tab = None;
        self.hide_all_native_edits();
        if tab == TabId::Scroll {
            if let Ok(c) = self.cfg.read() {
                self.scroll_inertia = c.modules.smooth_scroll.inertia_factor;
            }
        } else if (tab == TabId::Devices && !self.devices_dirty)
            || (tab == TabId::Games && !self.games_dirty)
        {
            self.sync_native_edits_from_cfg();
        }
        compress_process_memory();
        self.invalidate();
    }

    fn trigger_save_flash(&mut self, tab: TabId) {
        self.save_flash_tab = Some(tab);
        unsafe {
            SetTimer(self.hwnd, TIMER_SAVE_FLASH, 1200, None);
        }
        self.invalidate();
    }

    fn save_current_config(&self) {
        if let Ok(c) = self.cfg.read() {
            save_config(&c);
        }
    }

    fn update_cfg(&mut self, flash: Option<TabId>, f: impl FnOnce(&mut AppConfig)) {
        if let Ok(mut c) = self.cfg.write() {
            f(&mut c);
        }
        self.save_current_config();
        match flash {
            Some(tab) => self.trigger_save_flash(tab),
            None => self.invalidate(),
        }
    }

    fn begin_slider_drag(&mut self, slider: ActiveSlider, x: i32) {
        self.dragging_slider = slider;
        unsafe { SetCapture(self.hwnd); }
        self.update_slider_from_x(x);
    }

    fn paint_card_start(
        &self,
        hdc: HDC,
        bounds: RECT,
        pad_x: i32,
        title_dy: i32,
        title: &str,
    ) -> (i32, i32) {
        draw_card_box(hdc, bounds);
        let (il, ir) = (bounds.left + pad_x, bounds.right - pad_x);
        draw_text(
            hdc,
            title,
            rc(il, bounds.top + title_dy, ir, bounds.top + title_dy + self.s(18)),
            self.fonts.card_title,
            HEX_TEXT_MUTED,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        (il, ir)
    }

    fn read_edit_text(hwnd: HWND) -> String {
        unsafe {
            let len = GetWindowTextLengthW(hwnd);
            if len <= 0 {
                return String::new();
            }
            let mut buf = vec![0u16; (len + 1) as usize];
            let actual = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32) as usize;
            String::from_utf16_lossy(&buf[..actual])
        }
    }

    fn start_ping(&mut self, idx: usize) {
        if idx >= DEVICE_SLOTS {
            return;
        }
        let ip = Self::read_edit_text(self.edit_dev_ips[idx]).trim().to_string();
        let port = Self::read_edit_text(self.edit_dev_ports[idx])
            .trim()
            .parse::<u16>()
            .ok()
            .filter(|&p| p > 0)
            .unwrap_or(KVM_DEFAULT_PORT);
        if ip.is_empty() {
            self.ping_states[idx] = PingState::Idle;
            self.invalidate();
            return;
        }
        self.ping_states[idx] = PingState::Pinging;
        self.invalidate();
        let pending = Arc::clone(&self.pending_pings);
        let hwnd_val = self.hwnd as usize;
        thread::spawn(move || {
            let ok = ping_target(&ip, port, 500);
            if let Ok(mut g) = pending.lock() {
                g.push((idx, ok));
            }
            unsafe {
                PostMessageW(hwnd_val as HWND, WM_PING_RESULT, 0, 0);
            }
        });
    }

    fn start_auto_detect(&mut self) {
        if self.is_scanning {
            return;
        }
        self.is_scanning = true;
        self.invalidate();
        let pending = Arc::clone(&self.pending_discover);
        let hwnd_val = self.hwnd as usize;
        thread::spawn(move || {
            let peers = discover_peers(Duration::from_millis(1500));
            if let Ok(mut g) = pending.lock() {
                *g = Some(peers);
            }
            unsafe {
                PostMessageW(hwnd_val as HWND, WM_DISCOVER_DONE, 0, 0);
            }
        });
    }

    fn paint(&mut self, hdc: HDC, client_rc: RECT) {
        let w = client_rc.right - client_rc.left;
        let h = client_rc.bottom - client_rc.top;
        if w <= 0 || h <= 0 {
            return;
        }

        self.viewport_height = h;

        with_double_buffer(hdc, w, h, |mem_dc| {
            let sidebar_w = self.s(240);
            for _ in 0..2 {
                self.hits.clear();
                self.row_hovers.clear();
                fill_solid(mem_dc, client_rc, HEX_BG_WINDOW);
                self.paint_sidebar(mem_dc, sidebar_w, h);
                if !self.paint_viewport(mem_dc, rc(sidebar_w, 0, w, h)) {
                    break;
                }
            }
        });
    }

    fn paint_divider(&self, hdc: HDC, left: i32, right: i32, y: i32) {
        fill_solid(hdc, rc(left, y - 1, right, y), HEX_BORDER_SUBTLE);
    }

    fn paint_row_shell(
        &mut self,
        hdc: HDC,
        inner_l: i32,
        inner_r: i32,
        ry: i32,
        row_h: i32,
        hover_id: Option<usize>,
        title: &str,
        desc: &str,
        right_reserved: i32,
        title_top: i32,
        title_bottom: i32,
        desc_top: i32,
        desc_bottom: i32,
    ) {
        if let Some(hid) = hover_id {
            let row_rc = rc(inner_l - self.s(6), ry, inner_r + self.s(6), ry + row_h - self.s(2));
            if self.hovered_row_id == Some(hid) {
                fill_solid(hdc, row_rc, HEX_BG_CARD_ROW_HOVER);
            }
            self.row_hovers.push(RowHoverRegion { rect: row_rc, id: hid });
        }
        let tl = inner_l + self.s(4);
        let tr = inner_r - right_reserved;
        draw_text(
            hdc,
            title,
            rc(tl, ry + title_top, tr, ry + title_bottom),
            self.fonts.label_bold,
            HEX_TEXT_PRIMARY,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        draw_text(
            hdc,
            desc,
            rc(tl, ry + desc_top, tr, ry + desc_bottom),
            self.fonts.desc,
            HEX_TEXT_SECONDARY,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
    }

    fn paint_action_bar(
        &mut self,
        hdc: HDC,
        left: i32,
        right: i32,
        y: i32,
        caption: &str,
        cap_right_pad: i32,
        btn_label: &str,
        btn_w: i32,
        tab: TabId,
        target: HitTarget,
    ) -> i32 {
        let bar_h = self.s(36);
        draw_text(
            hdc,
            caption,
            rc(left, y, right - cap_right_pad, y + bar_h),
            self.fonts.caption,
            HEX_TEXT_MUTED,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        let flashed = self.save_flash_tab == Some(tab);
        self.paint_button(
            hdc,
            rc(right - btn_w, y + self.s(2), right, y + bar_h - self.s(2)),
            if flashed { "✓ Saved" } else { btn_label },
            if flashed { "success" } else { "primary" },
            target,
            false,
        );
        y + bar_h + self.s(10)
    }

    fn position_child_edit(hwnd_edit: HWND, box_rc: RECT, vp: RECT, pad_x: i32, pad_y: i32, min_w: i32, min_h: i32) {
        if hwnd_edit.is_null() {
            return;
        }
        unsafe {
            let nx = box_rc.left + pad_x;
            let raw_top = box_rc.top + pad_y;
            let raw_bot = box_rc.bottom - pad_y;
            let clip_top = raw_top.max(vp.top + 2);
            let clip_bot = raw_bot.min(vp.bottom - 2);
            let nw = box_rc.right - box_rc.left - pad_x * 2;
            let nh = clip_bot - clip_top;
            let visible = nw >= min_w && nh >= min_h;
            if visible {
                let mut cur: RECT = std::mem::zeroed();
                let changed = if GetWindowRect(hwnd_edit, &mut cur) != 0 {
                    (cur.right - cur.left) != nw || (cur.bottom - cur.top) != nh
                } else {
                    true
                };
                MoveWindow(hwnd_edit, nx, clip_top, nw, nh, if changed { 1 } else { 0 });
                ShowWindow(hwnd_edit, SW_SHOW);
            } else {
                ShowWindow(hwnd_edit, SW_HIDE);
            }
        }
    }

    fn paint_sidebar(&mut self, hdc: HDC, sidebar_w: i32, h: i32) {
        fill_solid(hdc, rc(0, 0, sidebar_w, h), HEX_BG_SIDEBAR);
        fill_solid(hdc, rc(sidebar_w - 1, 0, sidebar_w, h), HEX_BORDER_SUBTLE);

        let pad_x = self.s(18);
        let top_y = self.s(22);

        // Exact OmniMouse logo matching System Tray icon (rounded white mouse + dark fill + blue wheel)
        let (lw, lh) = (self.s(17) as f32, self.s(23) as f32);
        let (lx, ly) = (pad_x as f32, (top_y + self.s(2)) as f32);
        let stroke = self.s(2) as f32;
        if let Some(g) = Graphics::from_hdc(hdc) {
            let lr = self.s(8) as f32;
            g.fill_rounded_rect(lx, ly, lw, lh, lr, rgb_to_argb(HEX_TEXT_PRIMARY));
            g.fill_rounded_rect(
                lx + stroke,
                ly + stroke,
                lw - stroke * 2.0,
                lh - stroke * 2.0,
                (lr - stroke).max(2.0),
                rgb_to_argb(HEX_BG_SIDEBAR),
            );
            let ww = (self.s(3) as f32).max(2.5);
            let wh = self.s(6) as f32;
            g.fill_rounded_rect(
                lx + (lw - ww) * 0.5,
                ly + self.s(4) as f32,
                ww,
                wh,
                ww * 0.5,
                rgb_to_argb(HEX_ACCENT_BLUE),
            );
        }

        let title_x = pad_x + self.s(24);
        draw_text(
            hdc,
            "OmniMouse",
            rc(title_x, top_y, sidebar_w - pad_x, top_y + self.s(26)),
            self.fonts.app_title,
            HEX_TEXT_PRIMARY,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );

        let mut ny = top_y + self.s(46);
        let nav_pad = self.s(12);
        let nav_h = self.s(38);
        let nav_gap = self.s(4);

        for &(tid, label, glyph) in TABS {
            let item_rc = rc(nav_pad, ny, sidebar_w - nav_pad, ny + nav_h);
            let is_active = self.active_tab == tid;
            let is_hover = self.hovered_target == Some(HitTarget::NavTab(tid));

            let bg = if is_active {
                HEX_BG_SIDEBAR_ACTIVE
            } else if is_hover {
                HEX_BG_SIDEBAR_HOVER
            } else {
                HEX_BG_SIDEBAR
            };
            if bg != HEX_BG_SIDEBAR {
                fill_solid(hdc, item_rc, bg);
            }
            if is_active {
                fill_solid(hdc, rc(item_rc.left, item_rc.top, item_rc.left + self.s(3), item_rc.bottom), HEX_ACCENT_BLUE);
            }

            draw_text(
                hdc,
                glyph,
                rc(item_rc.left + self.s(10), item_rc.top, item_rc.left + self.s(34), item_rc.bottom),
                self.fonts.glyph,
                if is_active { HEX_ACCENT_BLUE } else { HEX_TEXT_MUTED },
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            draw_text(
                hdc,
                label,
                rc(item_rc.left + self.s(38), item_rc.top, item_rc.right - self.s(8), item_rc.bottom),
                if is_active { self.fonts.nav_bold } else { self.fonts.nav },
                if is_active { HEX_TEXT_PRIMARY } else { HEX_TEXT_SECONDARY },
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );

            self.hits.push(HitRegion {
                rect: item_rc,
                target: HitTarget::NavTab(tid),
            });
            ny += nav_h + nav_gap;
        }

        if self.hook.is_uipi_blocked() {
            let warn_rc = rc(nav_pad, h - self.s(66), sidebar_w - nav_pad, h - self.s(16));
            box_solid(hdc, warn_rc, 0x2F2217, 0x9E6A03);
            draw_text(
                hdc,
                "⚠ Elevated App Focused",
                rc(warn_rc.left + self.s(10), warn_rc.top + self.s(6), warn_rc.right - self.s(10), warn_rc.top + self.s(24)),
                self.fonts.badge_small,
                0xF0A830,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );
            draw_text(
                hdc,
                "Run OmniMouse as Admin to remap Admin windows",
                rc(warn_rc.left + self.s(10), warn_rc.top + self.s(24), warn_rc.right - self.s(10), warn_rc.bottom - self.s(4)),
                self.fonts.caption,
                HEX_TEXT_SECONDARY,
                DT_LEFT | DT_WORDBREAK,
            );
        }
    }

    fn paint_viewport(&mut self, hdc: HDC, vp: RECT) -> bool {
        let pad_x = self.s(26);
        let pad_y = self.s(20);
        let left = vp.left + pad_x;
        let right = vp.right - pad_x;
        let start_y = pad_y - self.scroll_y;

        let end_y = match self.active_tab {
            TabId::Remap => self.paint_remap_view(hdc, left, right, start_y),
            TabId::Features => self.paint_features_view(hdc, left, right, start_y),
            TabId::Scroll => self.paint_scroll_view(hdc, left, right, start_y),
            TabId::Devices => self.paint_devices_view(hdc, left, right, start_y, vp),
            TabId::Games => self.paint_games_view(hdc, left, right, start_y, vp),
        };

        self.content_height = (end_y + self.scroll_y) + pad_y;
        let max_scroll = (self.content_height - (vp.bottom - vp.top)).max(0);
        if self.scroll_y > max_scroll || self.scroll_y < 0 {
            self.scroll_y = self.scroll_y.clamp(0, max_scroll);
            return true;
        }

        if max_scroll > 0 {
            let vp_h = (vp.bottom - vp.top) as f32;
            let ratio = (vp_h / self.content_height as f32).clamp(0.12, 1.0);
            let thumb_h = (vp_h * ratio).max(32.0);
            let scroll_frac = self.scroll_y as f32 / max_scroll as f32;
            let thumb_y = 6.0 + scroll_frac * (vp_h - thumb_h - 12.0);
            let sb_w = self.s(6) as f32;
            let sb_x = (vp.right - self.s(10)) as f32;
            if let Some(g) = Graphics::from_hdc(hdc) {
                g.fill_rounded_rect(sb_x, thumb_y, sb_w, thumb_h, sb_w * 0.5, rgb_to_argb(0x3A3A40));
            }
        }
        false
    }

    fn paint_page_header(&self, hdc: HDC, left: i32, right: i32, y: i32, title: &str) -> i32 {
        draw_text(
            hdc,
            title,
            rc(left, y, right, y + self.s(28)),
            self.fonts.page_title,
            HEX_TEXT_PRIMARY,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        y + self.s(38)
    }

    fn paint_button(
        &mut self,
        hdc: HDC,
        rect: RECT,
        text: &str,
        kind: &str,
        target: HitTarget,
        small_font: bool,
    ) {
        let hovered = self.hovered_target.as_ref() == Some(&target);
        let (bg, fg, border) = match kind {
            "primary" => (
                if hovered { HEX_ACCENT_BLUE_HOVER } else { HEX_ACCENT_BLUE },
                HEX_TEXT_PRIMARY,
                HEX_ACCENT_BLUE,
            ),
            "destructive" => (
                if hovered { 0x3D2427 } else { 0x2C2C32 },
                if hovered { 0xFF6961 } else { HEX_ACCENT_RED },
                0x483236,
            ),
            "success" => (
                if hovered { 0x28A745 } else { HEX_ACCENT_GREEN },
                HEX_TEXT_PRIMARY,
                HEX_ACCENT_GREEN,
            ),
            _ => (
                if hovered { 0x34343B } else { 0x28282E },
                HEX_TEXT_PRIMARY,
                HEX_BORDER_CARD,
            ),
        };

        box_solid(hdc, rect, bg, border);
        draw_text(
            hdc,
            text,
            rect,
            if small_font { self.fonts.caption } else { self.fonts.label_bold },
            fg,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        self.hits.push(HitRegion { rect, target });
    }

    fn paint_dropdown(&mut self, hdc: HDC, rect: RECT, value: &str, target: HitTarget) {
        let hovered = self.hovered_target.as_ref() == Some(&target);
        box_solid(
            hdc,
            rect,
            if hovered { HEX_BG_CARD_ROW_HOVER } else { HEX_BG_CARD_ROW },
            if hovered { HEX_BORDER_FOCUS } else { HEX_BORDER_CARD },
        );

        draw_text(
            hdc,
            value,
            rc(rect.left + self.s(12), rect.top, rect.right - self.s(28), rect.bottom),
            self.fonts.label,
            HEX_TEXT_PRIMARY,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        draw_text(
            hdc,
            "▾",
            rc(rect.right - self.s(26), rect.top, rect.right - self.s(6), rect.bottom),
            self.fonts.label,
            if hovered { HEX_TEXT_PRIMARY } else { HEX_TEXT_SECONDARY },
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
        self.hits.push(HitRegion { rect, target });
    }

    fn paint_toggle(&mut self, hdc: HDC, right_x: i32, center_y: i32, is_on: bool, target: HitTarget) {
        let tw = self.s(44);
        let th = self.s(24);
        let x = right_x - tw;
        let y = center_y - th / 2;

        if let Some(g) = Graphics::from_hdc(hdc) {
            let track_col = if is_on { HEX_ACCENT_GREEN } else { HEX_TOGGLE_OFF };
            g.fill_rounded_rect(x as f32, y as f32, tw as f32, th as f32, (th as f32) * 0.5, rgb_to_argb(track_col));
            let m = self.s(2) as f32;
            let d = (th as f32) - m * 2.0;
            let tx = if is_on { (x as f32) + (tw as f32) - d - m } else { (x as f32) + m };
            g.fill_ellipse(tx, (y as f32) + m, d, d, rgb_to_argb(0xFFFFFF));
        }

        self.hits.push(HitRegion {
            rect: rc(x - self.s(4), y - self.s(4), x + tw + self.s(4), y + th + self.s(4)),
            target,
        });
    }

    fn paint_slider(
        &mut self,
        hdc: HDC,
        right_x: i32,
        center_y: i32,
        frac: f32,
        badge_text: &str,
        target: HitTarget,
    ) {
        let badge_w = self.s(62);
        let badge_h = self.s(26);
        let badge_rc = rc(right_x - badge_w, center_y - badge_h / 2, right_x, center_y + badge_h / 2);
        box_solid(hdc, badge_rc, HEX_BG_INPUT, HEX_BORDER_SUBTLE);
        draw_text(
            hdc,
            badge_text,
            badge_rc,
            self.fonts.label_bold,
            HEX_ACCENT_BLUE,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        let track_w = self.s(130);
        let track_h = self.s(6);
        let track_right = badge_rc.left - self.s(12);
        let track_left = track_right - track_w;
        let track_y = center_y - track_h / 2;

        let clamped = frac.clamp(0.0, 1.0);
        if let Some(g) = Graphics::from_hdc(hdc) {
            g.fill_rounded_rect(
                track_left as f32,
                track_y as f32,
                track_w as f32,
                track_h as f32,
                (track_h as f32) * 0.5,
                rgb_to_argb(HEX_BG_INPUT),
            );
            let fill_w = (track_w as f32 * clamped).max(track_h as f32);
            g.fill_rounded_rect(
                track_left as f32,
                track_y as f32,
                fill_w,
                track_h as f32,
                (track_h as f32) * 0.5,
                rgb_to_argb(HEX_ACCENT_BLUE),
            );
            let thumb_d = self.s(16) as f32;
            let thumb_cx = track_left as f32 + clamped * (track_w as f32);
            g.fill_ellipse(
                thumb_cx - thumb_d * 0.5,
                center_y as f32 - thumb_d * 0.5,
                thumb_d,
                thumb_d,
                rgb_to_argb(0xFFFFFF),
            );
        }

        self.slider_track_rect = rc(track_left, track_y, track_right, track_y + track_h);
        self.hits.push(HitRegion {
            rect: rc(track_left - self.s(8), center_y - self.s(14), track_right + self.s(8), center_y + self.s(14)),
            target,
        });
    }

    // =========================================================================
    // VIEW 1: BUTTONS & PROFILE REMAPPING
    // =========================================================================
    fn paint_remap_view(&mut self, hdc: HDC, left: i32, right: i32, y0: i32) -> i32 {
        let mut y = self.paint_page_header(hdc, left, right, y0, "Buttons & Profile Remapping");

        let (cur_prof_name, cur_proc_target) = self
            .cfg
            .read()
            .ok()
            .and_then(|c| {
                c.profiles
                    .get(self.selected_profile_idx)
                    .or_else(|| c.profiles.first())
                    .map(|p| (p.name.clone(), p.process.clone()))
            })
            .unwrap_or_else(|| ("Default (Global)".into(), "*".into()));

        // Card 1: Profile Selector
        let card1_rc = rc(left, y, right, y + self.s(86));
        draw_card_box(hdc, card1_rc);

        let inner_l = card1_rc.left + self.s(18);
        let inner_r = card1_rc.right - self.s(18);
        let row1_y = card1_rc.top + self.s(12);

        draw_text(
            hdc,
            "ACTIVE APPLICATION PROFILE",
            rc(inner_l, row1_y, inner_l + self.s(250), row1_y + self.s(22)),
            self.fonts.card_title,
            HEX_TEXT_MUTED,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );

        let live_disp = if self.live_proc_name.is_empty() {
            "● Auto-Adjust: Active".to_string()
        } else {
            format!("● Auto-Adjust: {}", capitalize_first(&self.live_proc_name))
        };
        let auto_badge_rc = rc(inner_r - self.s(164), row1_y, inner_r, row1_y + self.s(22));
        fill_solid(hdc, auto_badge_rc, HEX_BG_CARD_ROW);
        draw_text(
            hdc,
            &live_disp,
            auto_badge_rc,
            self.fonts.caption,
            HEX_ACCENT_GREEN,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );

        let af_rc = rc(auto_badge_rc.left - self.s(8) - self.s(132), row1_y, auto_badge_rc.left - self.s(8), row1_y + self.s(22));
        self.paint_button(
            hdc,
            af_rc,
            if self.auto_follow_app { "⚡ Auto-Follow: ON" } else { "⚡ Auto-Follow: OFF" },
            if self.auto_follow_app { "primary" } else { "secondary" },
            HitTarget::AutoFollowBtn,
            true,
        );

        let row2_y = row1_y + self.s(30);
        let ctrl_h = self.s(32);

        let del_rc = rc(inner_r - self.s(64), row2_y, inner_r, row2_y + ctrl_h);
        self.paint_button(hdc, del_rc, "Delete", "destructive", HitTarget::DeleteProfileBtn, true);

        let add_rc = rc(del_rc.left - self.s(6) - self.s(96), row2_y, del_rc.left - self.s(6), row2_y + ctrl_h);
        self.paint_button(hdc, add_rc, "+ New Profile", "secondary", HitTarget::NewProfileBtn, true);

        let edit_rc = rc(add_rc.left - self.s(6) - self.s(54), row2_y, add_rc.left - self.s(6), row2_y + ctrl_h);
        self.paint_button(hdc, edit_rc, "Edit", "secondary", HitTarget::EditProfileBtn, true);

        let chip_txt = format!("Target: {}", cur_proc_target);
        let chip_w = self.s((chip_txt.len() as i32 * 7 + 20).clamp(80, 152));
        let chip_rc = rc(edit_rc.left - self.s(10) - chip_w, row2_y, edit_rc.left - self.s(10), row2_y + ctrl_h);
        box_solid(hdc, chip_rc, HEX_BG_INPUT, HEX_BORDER_SUBTLE);
        draw_text(
            hdc,
            &chip_txt,
            chip_rc,
            self.fonts.code,
            HEX_ACCENT_BLUE,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );

        self.paint_dropdown(
            hdc,
            rc(inner_l, row2_y, chip_rc.left - self.s(12), row2_y + ctrl_h),
            &cur_prof_name,
            HitTarget::ProfileDropdown,
        );

        y = card1_rc.bottom + self.s(14);

        // Card 2: BUTTON ASSIGNMENTS (9 laser-aligned rows)
        let row_h = self.s(42);
        let card2_h = self.s(48) + (BUTTON_KEYS.len() as i32) * row_h + self.s(10);
        let card2_rc = rc(left, y, right, y + card2_h);
        let (m_l, m_r) = self.paint_card_start(hdc, card2_rc, self.s(20), self.s(14), "BUTTON ASSIGNMENTS");

        let col_w = self.s(250);
        let mut ry = card2_rc.top + self.s(42);

        for (idx, &b_name) in BUTTON_KEYS.iter().enumerate() {
            let row_rc = rc(m_l - self.s(6), ry, m_r + self.s(6), ry + row_h - self.s(2));
            if self.hovered_row_id == Some(idx) {
                fill_solid(hdc, row_rc, HEX_BG_CARD_ROW_HOVER);
            }
            self.row_hovers.push(RowHoverRegion { rect: row_rc, id: idx });

            let name_w = measure_text_width(hdc, b_name, self.fonts.label_bold);
            draw_text(
                hdc,
                b_name,
                rc(m_l, ry, m_l + name_w + self.s(2), ry + row_h - self.s(2)),
                self.fonts.label_bold,
                HEX_TEXT_PRIMARY,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );

            let b_type = button_type_badge(b_name);
            let bt_w = measure_text_width(hdc, b_type, self.fonts.badge_small) + self.s(12);
            let bt_rc = rc(
                m_l + name_w + self.s(8),
                ry + self.s(10),
                (m_l + name_w + self.s(8) + bt_w).min(m_l + col_w),
                ry + row_h - self.s(12),
            );
            fill_solid(hdc, bt_rc, HEX_BG_CARD_ROW);
            draw_text(
                hdc,
                b_type,
                bt_rc,
                self.fonts.badge_small,
                HEX_TEXT_MUTED,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );

            let cur_val = self
                .button_selections
                .get(idx)
                .cloned()
                .unwrap_or_else(|| ACTION_PRESETS[0].to_string());
            self.paint_dropdown(
                hdc,
                rc(m_l + col_w + self.s(10), ry + self.s(5), m_r, ry + row_h - self.s(7)),
                &cur_val,
                HitTarget::ButtonDropdown(idx),
            );

            if idx + 1 < BUTTON_KEYS.len() {
                self.paint_divider(hdc, m_l, m_r, ry + row_h);
            }
            ry += row_h;
        }

        y = card2_rc.bottom + self.s(14);
        let bar_h = self.s(36);
        let apply_w = self.s(138);
        let reset_w = self.s(126);
        let apply_rc = rc(right - apply_w, y + self.s(2), right, y + bar_h - self.s(2));
        let reset_rc = rc(apply_rc.left - self.s(8) - reset_w, y + self.s(2), apply_rc.left - self.s(8), y + bar_h - self.s(2));
        draw_text(
            hdc,
            "Changes take effect immediately in the low-level hook.",
            rc(left, y, reset_rc.left - self.s(12), y + bar_h),
            self.fonts.caption,
            HEX_TEXT_MUTED,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        self.paint_button(hdc, reset_rc, "Reset Defaults", "secondary", HitTarget::ResetDefaultsBtn, true);
        let flashed = self.save_flash_tab == Some(TabId::Remap);
        self.paint_button(
            hdc,
            apply_rc,
            if flashed { "✓ Saved" } else { "Apply Changes" },
            if flashed { "success" } else { "primary" },
            HitTarget::ApplyRemapBtn,
            false,
        );
        y + bar_h + self.s(10)
    }

    // =========================================================================
    // VIEW 2: CORE SUPERPOWERS
    // =========================================================================
    fn paint_features_view(&mut self, hdc: HDC, left: i32, right: i32, y0: i32) -> i32 {
        let mut y = self.paint_page_header(hdc, left, right, y0, "Core Superpowers");

        let row_h = self.s(54);
        let card_h = self.s(46) + (FEATURE_SPECS.len() as i32) * row_h + self.s(10);
        let card_rc = rc(left, y, right, y + card_h);
        let (inner_l, inner_r) = self.paint_card_start(
            hdc,
            card_rc,
            self.s(18),
            self.s(14),
            "SYSTEM MODULES & BACKGROUND SERVICES",
        );

        let states = self.cfg.read().map(|c| c.feature_flags()).unwrap_or([false; 12]);

        let mut ry = card_rc.top + self.s(42);
        let (t1, t2, d1, d2, rp) = (self.s(6), self.s(26), self.s(26), row_h - self.s(6), self.s(64));
        for (idx, &(title, desc)) in FEATURE_SPECS.iter().enumerate() {
            self.paint_row_shell(hdc, inner_l, inner_r, ry, row_h, Some(100 + idx), title, desc, rp, t1, t2, d1, d2);
            self.paint_toggle(hdc, inner_r - self.s(4), ry + row_h / 2, states[idx], HitTarget::FeatureToggle(idx));
            if idx + 1 < FEATURE_SPECS.len() {
                self.paint_divider(hdc, inner_l, inner_r, ry + row_h);
            }
            ry += row_h;
        }

        // General & System Behavior Card (exposes all missing AppConfig general/timing fields)
        let (gen_start, gen_tray, gen_dev_toast, gen_bypass, win_resize, smart_hold, vol_step, shake_px) = self
            .cfg
            .read()
            .map(|c| {
                (
                    c.general.start_with_windows,
                    c.general.minimize_to_tray_on_close,
                    c.general.notify_on_device_switch,
                    c.general.game_auto_bypass,
                    c.modules.anywhere_window_drag.resize_enabled,
                    c.modules.smart_remap.hold_threshold_ms,
                    c.modules.taskbar_scroll_volume.volume_step,
                    c.modules.shake_spotlight.threshold_px,
                )
            })
            .unwrap_or((true, true, true, true, true, 250, 2, 80));

        y = card_rc.bottom + self.s(14);
        let g_rows = 8i32;
        let g_card_rc = rc(left, y, right, y + self.s(46) + g_rows * row_h + self.s(10));
        let (gl, gr) = self.paint_card_start(
            hdc,
            g_card_rc,
            self.s(18),
            self.s(14),
            "GENERAL BEHAVIOR & SENSITIVITY",
        );
        let mut gry = g_card_rc.top + self.s(42);
        let gen_toggles = [
            (250, "Start with Windows", "Launch OmniMouse Studio automatically on sign-in", gen_start, GeneralToggleKind::StartWithWindows),
            (251, "Minimize to System Tray on Close", "Hide window to notification tray instead of quitting", gen_tray, GeneralToggleKind::MinimizeToTray),
            (252, "KVM Device Switch Toast", "Show HUD notification when switching active PC target", gen_dev_toast, GeneralToggleKind::NotifyDeviceSwitch),
            (253, "Anywhere Window Resize (Alt + Right Click)", "Hold Alt + Right Click anywhere to resize windows", win_resize, GeneralToggleKind::WindowResize),
            (254, "Automatic Game Bypass", "Suspend remaps & effects while blacklisted games are focused", gen_bypass, GeneralToggleKind::GameAutoBypass),
        ];
        for (hid, title, desc, on, kind) in gen_toggles {
            self.paint_row_shell(hdc, gl, gr, gry, row_h, Some(hid), title, desc, rp, t1, t2, d1, d2);
            self.paint_toggle(hdc, gr - self.s(4), gry + row_h / 2, on, HitTarget::GeneralToggle(kind));
            self.paint_divider(hdc, gl, gr, gry + row_h);
            gry += row_h;
        }

        // Smart Hold Threshold stepper
        self.paint_row_shell(hdc, gl, gr, gry, row_h, Some(255), "Side Button Long-Press Hold Threshold", "Hold time before Button 4/5 triggers Long Press remap", self.s(156), t1, t2, d1, d2);
        let bw = self.s(28);
        let val_w = self.s(64);
        let cy = gry + row_h / 2;
        self.paint_button(hdc, rc(gr - bw * 2 - val_w - self.s(12), cy - self.s(13), gr - bw - val_w - self.s(8), cy + self.s(13)), "-", "secondary", HitTarget::SmartHoldStep(-25), true);
        draw_text(hdc, &format!("{} ms", smart_hold), rc(gr - bw - val_w - self.s(4), cy - self.s(13), gr - bw - self.s(4), cy + self.s(13)), self.fonts.label_bold, HEX_ACCENT_BLUE, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        self.paint_button(hdc, rc(gr - bw, cy - self.s(13), gr, cy + self.s(13)), "+", "secondary", HitTarget::SmartHoldStep(25), true);
        self.paint_divider(hdc, gl, gr, gry + row_h);
        gry += row_h;

        // Taskbar Volume Step stepper
        self.paint_row_shell(hdc, gl, gr, gry, row_h, Some(256), "Taskbar Hover Volume Step", "Volume step count applied per scroll tick over taskbar", self.s(156), t1, t2, d1, d2);
        let cy2 = gry + row_h / 2;
        self.paint_button(hdc, rc(gr - bw * 2 - val_w - self.s(12), cy2 - self.s(13), gr - bw - val_w - self.s(8), cy2 + self.s(13)), "-", "secondary", HitTarget::VolStep(-1), true);
        draw_text(hdc, &format!("{}x", vol_step), rc(gr - bw - val_w - self.s(4), cy2 - self.s(13), gr - bw - self.s(4), cy2 + self.s(13)), self.fonts.label_bold, HEX_ACCENT_BLUE, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        self.paint_button(hdc, rc(gr - bw, cy2 - self.s(13), gr, cy2 + self.s(13)), "+", "secondary", HitTarget::VolStep(1), true);
        self.paint_divider(hdc, gl, gr, gry + row_h);
        gry += row_h;

        // Shake-to-Find Threshold stepper
        self.paint_row_shell(hdc, gl, gr, gry, row_h, Some(257), "Shake-to-Find Trigger Threshold", "Minimum cursor shake reversal span (lower = more sensitive)", self.s(156), t1, t2, d1, d2);
        let cy3 = gry + row_h / 2;
        self.paint_button(hdc, rc(gr - bw * 2 - val_w - self.s(12), cy3 - self.s(13), gr - bw - val_w - self.s(8), cy3 + self.s(13)), "-", "secondary", HitTarget::ShakeStep(-10), true);
        draw_text(hdc, &format!("{} px", shake_px), rc(gr - bw - val_w - self.s(4), cy3 - self.s(13), gr - bw - self.s(4), cy3 + self.s(13)), self.fonts.label_bold, HEX_ACCENT_BLUE, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        self.paint_button(hdc, rc(gr - bw, cy3 - self.s(13), gr, cy3 + self.s(13)), "+", "secondary", HitTarget::ShakeStep(10), true);

        y = g_card_rc.bottom + self.s(12);
        draw_text(
            hdc,
            "Feature state modifications take effect instantly with zero restart required.",
            rc(left, y, right, y + self.s(24)),
            self.fonts.caption,
            HEX_TEXT_MUTED,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        y + self.s(30)
    }

    // =========================================================================
    // VIEW 3: SCROLL PHYSICS
    // =========================================================================
    fn paint_scroll_view(&mut self, hdc: HDC, left: i32, right: i32, y0: i32) -> i32 {
        let mut y = self.paint_page_header(hdc, left, right, y0, "Scroll Physics & Dynamics");

        let (free_spin, reverse_dir) = self
            .cfg
            .read()
            .map(|c| (c.modules.smooth_scroll.free_spin_simulation, c.modules.smooth_scroll.reverse_direction))
            .unwrap_or((true, false));

        let row_h = self.s(62);
        let card_h = self.s(46) + row_h * 3 + self.s(10);
        let card_rc = rc(left, y, right, y + card_h);
        let (inner_l, inner_r) = self.paint_card_start(
            hdc,
            card_rc,
            self.s(18),
            self.s(14),
            "WHEEL INERTIA & DIRECTION DYNAMICS",
        );

        let mut ry = card_rc.top + self.s(42);
        let (t1, t2, d1, d2) = (self.s(10), self.s(30), self.s(30), row_h - self.s(8));

        let toggle_rows = [
            (
                201,
                "Virtual MagSpeed Free-Spin",
                "Detects rapid wheel flicks and continues smooth inertia glide across hundreds of lines",
                free_spin,
                HitTarget::ScrollFreeSpinToggle,
            ),
            (
                202,
                "Natural Scroll Direction (macOS)",
                "Inverts vertical scroll direction naturally without touching the Windows Registry",
                reverse_dir,
                HitTarget::ScrollReverseToggle,
            ),
        ];
        for (hid, title, desc, on, target) in toggle_rows {
            self.paint_row_shell(hdc, inner_l, inner_r, ry, row_h, Some(hid), title, desc, self.s(64), t1, t2, d1, d2);
            self.paint_toggle(hdc, inner_r - self.s(4), ry + row_h / 2, on, target);
            self.paint_divider(hdc, inner_l, inner_r, ry + row_h);
            ry += row_h;
        }

        // Row 3: Inertia Factor Slider (0.70 .. 0.96)
        self.paint_row_shell(
            hdc,
            inner_l,
            inner_r,
            ry,
            row_h,
            None,
            "Momentum Decay / Inertia Factor",
            "Higher values create longer floating glides (Default: 0.88)",
            self.s(220),
            t1,
            t2,
            d1,
            d2,
        );
        let frac = ((self.scroll_inertia - SCROLL_INERTIA_MIN) / (SCROLL_INERTIA_MAX - SCROLL_INERTIA_MIN)) as f32;
        let badge = format!("{:.2}", self.scroll_inertia);
        self.paint_slider(hdc, inner_r - self.s(4), ry + row_h / 2, frac, &badge, HitTarget::ScrollInertiaSlider);

        y = card_rc.bottom + self.s(14);
        self.paint_action_bar(
            hdc,
            left,
            right,
            y,
            "Physics calculations run on a dedicated high-frequency thread with 0ms lag.",
            self.s(200),
            "Save Physics Parameters",
            self.s(190),
            TabId::Scroll,
            HitTarget::SaveScrollBtn,
        )
    }

    // =========================================================================
    // VIEW 4: CROSS-DEVICE KVM
    // =========================================================================
    fn paint_devices_view(&mut self, hdc: HDC, left: i32, right: i32, y0: i32, vp: RECT) -> i32 {
        let mut y = self.paint_page_header(hdc, left, right, y0, "Cross-Device Pointer Routing");

        // Card 1: Connectivity & Bluetooth PAN Guide
        let card1_rc = rc(left, y, right, y + self.s(192));
        let (inner_l, inner_r) = self.paint_card_start(
            hdc,
            card1_rc,
            self.s(18),
            self.s(12),
            "CONNECTIVITY & TRANSPORT OPTIONS",
        );

        let info_y = card1_rc.top + self.s(36);
        let info_h = self.s(26);
        let listen_rc = rc(inner_l, info_y, inner_l + self.s(154), info_y + info_h);
        fill_solid(hdc, listen_rc, HEX_BG_CARD_ROW);
        let kvm_enabled = self
            .cfg
            .read()
            .map(|c| c.modules.device_switcher.enabled)
            .unwrap_or(true);
        let listening = self.hook.kvm.is_listening();
        let active_port = self.hook.kvm.listening_port();
        let (listen_lbl, listen_col) = if !kvm_enabled {
            ("● KVM Server Off".to_string(), HEX_TEXT_MUTED)
        } else if listening {
            (format!("● Port {} Listening", active_port), HEX_ACCENT_GREEN)
        } else {
            (format!("● Port {} Busy", active_port), HEX_ACCENT_RED)
        };
        draw_text(
            hdc,
            &listen_lbl,
            listen_rc,
            self.fonts.caption,
            listen_col,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );

        let pc_txt = format!("This PC: {} ({})", self.local_hostname, self.local_primary_ip);
        let det_w = self.s(154);
        draw_text(
            hdc,
            &pc_txt,
            rc(listen_rc.right + self.s(10), info_y, inner_r - det_w - self.s(10), info_y + info_h),
            self.fonts.caption,
            HEX_TEXT_PRIMARY,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );

        self.paint_button(
            hdc,
            rc(inner_r - det_w, info_y, inner_r, info_y + info_h),
            if self.is_scanning { "Scanning..." } else { "🔍 Auto-Detect Devices" },
            "secondary",
            HitTarget::AutoDetectBtn,
            true,
        );

        let guide_rc = rc(inner_l, info_y + info_h + self.s(10), inner_r, card1_rc.bottom - self.s(12));
        box_solid(hdc, guide_rc, HEX_BG_INPUT, HEX_BORDER_SUBTLE);

        draw_text(
            hdc,
            "💡 Direct PC-to-PC Connection Options (No Router Needed):",
            rc(guide_rc.left + self.s(12), guide_rc.top + self.s(8), guide_rc.right - self.s(12), guide_rc.top + self.s(26)),
            self.fonts.label_bold,
            HEX_ACCENT_BLUE,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );

        let guide_body = "• Wi-Fi / Local LAN: Connect both PCs to the same Wi-Fi or router (<1ms low-latency routing).\n\
• Bluetooth PAN (Direct PC-to-PC): Pair both laptops in Windows Settings, open Network Connections (ncpa.cpl), right-click the Bluetooth adapter > Connect using > Direct connection (PAN). Windows assigns local IPs automatically!\n\
• Wi-Fi Direct / Hotspot: Enable Mobile Hotspot on one PC and join from the other.";
        draw_text(
            hdc,
            guide_body,
            rc(guide_rc.left + self.s(12), guide_rc.top + self.s(28), guide_rc.right - self.s(12), guide_rc.bottom - self.s(6)),
            self.fonts.desc,
            HEX_TEXT_SECONDARY,
            DT_LEFT | DT_WORDBREAK,
        );

        y = card1_rc.bottom + self.s(14);

        // Card 2: Routing Targets (3 rows with native dark EDIT boxes)
        let row_h = self.s(48);
        let card2_h = self.s(46) + row_h * (DEVICE_SLOTS as i32) + self.s(8);
        let card2_rc = rc(left, y, right, y + card2_h);
        self.paint_card_start(hdc, card2_rc, self.s(18), self.s(12), "ROUTING TARGETS (3-DEVICE KVM)");

        let mut ry = card2_rc.top + self.s(40);
        for i in 0..DEVICE_SLOTS {
            let badge_txt = if i == 0 { "Target 1 (Local)".to_string() } else { format!("Target {}", i + 1) };
            let badge_rc = rc(inner_l, ry + self.s(8), inner_l + self.s(98), ry + self.s(36));
            fill_solid(hdc, badge_rc, HEX_BG_CARD_ROW);
            draw_text(
                hdc,
                &badge_txt,
                badge_rc,
                self.fonts.label_bold,
                if i == 0 { HEX_ACCENT_GREEN } else { HEX_ACCENT_BLUE },
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );

            let mut fx = badge_rc.right + self.s(8);
            let mut port_box_right = fx;
            for (lbl, lbl_w, gap, box_w, edit_hwnd) in [
                ("Name:", 38, 40, 102, self.edit_dev_names[i]),
                ("IP:", 18, 20, 106, self.edit_dev_ips[i]),
                ("Port:", 30, 32, 52, self.edit_dev_ports[i]),
            ] {
                draw_text(
                    hdc,
                    lbl,
                    rc(fx, ry + self.s(8), fx + self.s(lbl_w), ry + self.s(36)),
                    self.fonts.caption,
                    HEX_TEXT_SECONDARY,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );
                let box_rc = rc(fx + self.s(gap), ry + self.s(8), fx + self.s(gap + box_w), ry + self.s(36));
                box_solid(hdc, box_rc, HEX_BG_INPUT, HEX_BORDER_CARD);
                Self::position_child_edit(edit_hwnd, box_rc, vp, self.s(5), self.s(4), 18, 14);
                port_box_right = box_rc.right;
                fx = box_rc.right + self.s(8);
            }

            let (st_txt, st_col) = match self.ping_states[i] {
                PingState::Idle => ("", HEX_TEXT_MUTED),
                PingState::Pinging => ("Pinging...", HEX_TEXT_MUTED),
                PingState::Online => ("✓ Online", HEX_ACCENT_GREEN),
                PingState::Offline => ("✗ Offline", HEX_ACCENT_RED),
            };
            if !st_txt.is_empty() {
                draw_text(
                    hdc,
                    st_txt,
                    rc(port_box_right + self.s(6), ry + self.s(8), (inner_r - self.s(62)).max(port_box_right + self.s(12)), ry + self.s(36)),
                    self.fonts.caption,
                    st_col,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );
            }

            if i > 0 {
                self.paint_button(
                    hdc,
                    rc(inner_r - self.s(58), ry + self.s(9), inner_r, ry + self.s(35)),
                    "⚡ Ping",
                    "secondary",
                    HitTarget::PingBtn(i),
                    true,
                );
            }
            if i + 1 < DEVICE_SLOTS {
                self.paint_divider(hdc, inner_l, inner_r, ry + row_h);
            }
            ry += row_h;
        }

        y = card2_rc.bottom + self.s(14);

        // Card 3: Activation Threshold Slider + Optional Pairing Key
        let card3_rc = rc(left, y, right, y + self.s(156));
        self.paint_card_start(
            hdc,
            card3_rc,
            self.s(18),
            self.s(12),
            "ACTIVATION THRESHOLD & PAIRING SECURITY",
        );

        let tr_y = card3_rc.top + self.s(40);
        draw_text(
            hdc,
            "Middle Click Long-Press Duration",
            rc(inner_l + self.s(4), tr_y, inner_r - self.s(220), tr_y + self.s(22)),
            self.fonts.label_bold,
            HEX_TEXT_PRIMARY,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        draw_text(
            hdc,
            "Hold duration required to trigger OSD popup instead of standard middle-click (Default: 260ms)",
            rc(inner_l + self.s(4), tr_y + self.s(22), inner_r - self.s(220), tr_y + self.s(44)),
            self.fonts.desc,
            HEX_TEXT_SECONDARY,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );

        let hold_frac = ((self.device_hold_ms as f32 - DEVICE_HOLD_MIN_MS as f32)
            / (DEVICE_HOLD_MAX_MS - DEVICE_HOLD_MIN_MS) as f32)
            .clamp(0.0, 1.0);
        let hold_badge = format!("{} ms", self.device_hold_ms);
        self.paint_slider(hdc, inner_r - self.s(4), tr_y + self.s(22), hold_frac, &hold_badge, HitTarget::DeviceHoldSlider);

        self.paint_divider(hdc, inner_l, inner_r, tr_y + self.s(52));
        let pk_y = tr_y + self.s(60);
        draw_text(
            hdc,
            "KVM Pairing Key (Optional)",
            rc(inner_l + self.s(4), pk_y, inner_r - self.s(220), pk_y + self.s(22)),
            self.fonts.label_bold,
            HEX_TEXT_PRIMARY,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        draw_text(
            hdc,
            "Shared token required from remote PCs (if blank, only listed Target IPs are allowed)",
            rc(inner_l + self.s(4), pk_y + self.s(22), inner_r - self.s(220), pk_y + self.s(44)),
            self.fonts.desc,
            HEX_TEXT_SECONDARY,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        let pk_box = rc(inner_r - self.s(200), pk_y + self.s(6), inner_r, pk_y + self.s(36));
        box_solid(hdc, pk_box, HEX_BG_INPUT, HEX_BORDER_CARD);
        Self::position_child_edit(self.edit_pairing_key, pk_box, vp, self.s(6), self.s(4), 40, 14);

        y = card3_rc.bottom + self.s(14);
        let kvm_hint = format!(
            "Hold Middle Click (>{}ms) anywhere to summon the 3-device switcher capsule.",
            self.device_hold_ms
        );
        self.paint_action_bar(
            hdc,
            left,
            right,
            y,
            &kvm_hint,
            self.s(210),
            "Save Devices Configuration",
            self.s(196),
            TabId::Devices,
            HitTarget::SaveDevicesBtn,
        )
    }

    // =========================================================================
    // VIEW 5: GAME BYPASS
    // =========================================================================
    fn paint_games_view(&mut self, hdc: HDC, left: i32, right: i32, y0: i32, vp: RECT) -> i32 {
        let mut y = self.paint_page_header(hdc, left, right, y0, "Competitive Game Passthrough");

        let (bypass_on, gc) = self
            .cfg
            .read()
            .map(|c| (c.general.game_auto_bypass, c.modules.game_cursor.clone()))
            .unwrap_or_default();
        let toggle_h = self.s(46);
        let t_card = rc(left, y, right, y + toggle_h);
        draw_card_box(hdc, t_card);
        let (tl, tr) = (t_card.left + self.s(18), t_card.right - self.s(18));
        self.paint_row_shell(
            hdc,
            tl,
            tr,
            t_card.top,
            toggle_h,
            Some(259),
            "Enable Automatic Game Bypass",
            "Bypass all remaps, scroll inertia, and Superpowers when a listed process is focused",
            self.s(64),
            self.s(4),
            self.s(22),
            self.s(22),
            toggle_h - self.s(4),
        );
        self.paint_toggle(hdc, tr - self.s(4), t_card.top + toggle_h / 2, bypass_on, HitTarget::GeneralToggle(GeneralToggleKind::GameAutoBypass));
        y = t_card.bottom + self.s(10);

        // Card 2: Game Bypass Cursor Overlay + Live Model Preview
        let gc_row_h = self.s(38);
        let gc_card_h = self.s(44) + self.s(46) + gc_row_h * 4 + self.s(8);
        let gc_card = rc(left, y, right, y + gc_card_h);
        let (gl, gr) = self.paint_card_start(
            hdc,
            gc_card,
            self.s(18),
            self.s(14),
            "GAME BYPASS CURSOR OVERLAY (BORDERLESS / WINDOWED)",
        );

        let prev_sz = self.s(34);
        let prev_rc = rc(gr - prev_sz, gc_card.top + self.s(8), gr, gc_card.top + self.s(8) + prev_sz);
        box_solid(hdc, prev_rc, HEX_BG_INPUT, HEX_BORDER_CARD);
        if let Some(g) = Graphics::from_hdc(hdc) {
            draw_cursor_model(
                &g,
                (prev_rc.left + prev_rc.right) as f32 * 0.5,
                (prev_rc.top + prev_rc.bottom) as f32 * 0.5,
                self.s(22) as f32,
                &gc.model,
                game_cursor_color_hex(&gc.color_name),
                true,
            );
        }

        let mut gry = gc_card.top + self.s(42);
        self.paint_row_shell(
            hdc,
            gl,
            gr,
            gry,
            toggle_h,
            Some(260),
            "Enable Custom Game Cursor Overlay",
            "Renders a click-through cursor/crosshair above games with 0% mouse hook delay",
            self.s(64),
            self.s(4),
            self.s(22),
            self.s(22),
            toggle_h - self.s(4),
        );
        self.paint_toggle(hdc, gr - self.s(4), gry + toggle_h / 2, gc.enabled, HitTarget::GameCursorToggle);
        self.paint_divider(hdc, gl, gr, gry + toggle_h);
        gry += toggle_h;

        let scope_lbl = if gc.always_on { "Always On (All Apps)" } else { "Blacklisted Games Only" };
        let pos_lbl = if gc.position_mode == "center" { "Center Screen Crosshair" } else { "Follow Mouse Cursor" };
        let size_lbl = game_cursor_size_label(gc.size_px);
        let dd_w = self.s(236);
        let dd_pad = self.s(7);

        let rows = [
            (261, "Activation Scope", "Choose whether cursor shows only during Game Bypass or everywhere", scope_lbl, HitTarget::GameCursorScopeDropdown),
            (262, "Cursor Position", "Follow mouse movement or lock reticle at active screen center", pos_lbl, HitTarget::GameCursorPosDropdown),
            (263, "Cursor Model", "Vector pointer or tactical reticle preset rendered on screen", gc.model.as_str(), HitTarget::GameCursorModelDropdown),
        ];
        for (hid, title, desc, val, target) in rows {
            self.paint_row_shell(hdc, gl, gr, gry, gc_row_h, Some(hid), title, desc, dd_w + self.s(12), self.s(4), self.s(22), self.s(22), gc_row_h - self.s(4));
            self.paint_dropdown(hdc, rc(gr - dd_w, gry + dd_pad, gr, gry + gc_row_h - dd_pad), val, target);
            self.paint_divider(hdc, gl, gr, gry + gc_row_h);
            gry += gc_row_h;
        }

        self.paint_row_shell(
            hdc,
            gl,
            gr,
            gry,
            gc_row_h,
            Some(264),
            "Color & Size",
            "High-contrast outline keeps cursor visible across dark and bright scenes",
            dd_w + self.s(12),
            self.s(4),
            self.s(22),
            self.s(22),
            gc_row_h - self.s(4),
        );
        let half_gap = self.s(8);
        let half_w = (dd_w - half_gap) / 2;
        self.paint_dropdown(
            hdc,
            rc(gr - dd_w, gry + dd_pad, gr - dd_w + half_w, gry + gc_row_h - dd_pad),
            &gc.color_name,
            HitTarget::GameCursorColorDropdown,
        );
        self.paint_dropdown(
            hdc,
            rc(gr - half_w, gry + dd_pad, gr, gry + gc_row_h - dd_pad),
            size_lbl,
            HitTarget::GameCursorSizeDropdown,
        );

        y = gc_card.bottom + self.s(10);

        let card_rc = rc(left, y, right, y + self.s(190));
        let (inner_l, inner_r) = self.paint_card_start(
            hdc,
            card_rc,
            self.s(18),
            self.s(12),
            "BLACKLISTED EXECUTABLES (AUTOMATIC HOOK BYPASS)",
        );
        draw_text(
            hdc,
            "Whenever one of these processes is in the foreground, OmniMouse passes all mouse events through untouched with 0% hook overhead.",
            rc(inner_l, card_rc.top + self.s(32), inner_r, card_rc.top + self.s(68)),
            self.fonts.desc,
            HEX_TEXT_SECONDARY,
            DT_LEFT | DT_WORDBREAK,
        );

        let box_rc = rc(inner_l, card_rc.top + self.s(72), inner_r, card_rc.bottom - self.s(14));
        box_solid(hdc, box_rc, HEX_BG_INPUT, HEX_BORDER_CARD);

        Self::position_child_edit(self.edit_blacklist, box_rc, vp, self.s(8), self.s(8), 40, 18);

        y = card_rc.bottom + self.s(10);
        self.paint_action_bar(
            hdc,
            left,
            right,
            y,
            "Enter one process filename per line (e.g. valorant.exe, cs2.exe, overwatch.exe).",
            self.s(160),
            "Save Blacklist",
            self.s(142),
            TabId::Games,
            HitTarget::SaveGamesBtn,
        )
    }

    fn update_slider_from_x(&mut self, x: i32) {
        let (l, r) = (self.slider_track_rect.left, self.slider_track_rect.right);
        if r <= l {
            return;
        }
        let frac = ((x - l) as f64 / (r - l) as f64).clamp(0.0, 1.0);
        match self.dragging_slider {
            ActiveSlider::ScrollInertia => {
                let raw = (SCROLL_INERTIA_MIN + frac * (SCROLL_INERTIA_MAX - SCROLL_INERTIA_MIN)) * 100.0;
                self.scroll_inertia = raw.round() / 100.0;
                self.invalidate();
            }
            ActiveSlider::DeviceHold => {
                let span = (DEVICE_HOLD_MAX_MS - DEVICE_HOLD_MIN_MS) as f64;
                self.device_hold_ms = (DEVICE_HOLD_MIN_MS as f64 + frac * span).round() as u64;
                self.invalidate();
            }
            ActiveSlider::None => {}
        }
    }

    fn handle_click(&mut self, x: i32, y: i32) {
        let Some((target, rect)) = self
            .hits
            .iter()
            .find(|h| pt_in_rect(x, y, h.rect))
            .map(|h| (h.target.clone(), h.rect))
        else {
            return;
        };

        match target {
            HitTarget::NavTab(tid) => self.switch_tab(tid),
            HitTarget::AutoFollowBtn => {
                self.auto_follow_app = !self.auto_follow_app;
                if let Ok(mut c) = self.cfg.write() {
                    c.general.auto_follow_profile_in_gui = self.auto_follow_app;
                }
                self.save_current_config();
                if self.auto_follow_app {
                    let cur_proc = self.hook.get_active_process_name(None);
                    let active_prof = self.hook.get_active_profile(&cur_proc);
                    self.apply_auto_profile_update(&active_prof.name, &cur_proc);
                }
                self.invalidate();
            }
            HitTarget::ProfileDropdown => {
                let names: Vec<String> = self
                    .cfg
                    .read()
                    .map(|c| c.profiles.iter().map(|p| p.name.clone()).collect())
                    .unwrap_or_default();
                let current = names.get(self.selected_profile_idx).cloned().unwrap_or_default();
                show_dark_dropdown(self.hwnd, rect, names, current, DropdownKind::Profile);
            }
            HitTarget::NewProfileBtn => show_new_profile_dialog(self.hwnd),
            HitTarget::EditProfileBtn => {
                let (idx, name, proc) = self
                    .cfg
                    .read()
                    .ok()
                    .and_then(|c| {
                        let i = self.selected_profile_idx.min(c.profiles.len().saturating_sub(1));
                        c.profiles.get(i).map(|p| (i, p.name.clone(), p.process.clone()))
                    })
                    .unwrap_or_else(|| (0, "Default (Global)".into(), "*".into()));
                show_edit_profile_dialog(self.hwnd, idx, &name, &proc);
            }
            HitTarget::DeleteProfileBtn => {
                let (count, name) = self
                    .cfg
                    .read()
                    .map(|c| {
                        let n = c.profiles.get(self.selected_profile_idx).map(|p| p.name.clone()).unwrap_or_default();
                        (c.profiles.len(), n)
                    })
                    .unwrap_or((0, String::new()));

                if count <= 1 || self.selected_profile_idx == 0 {
                    let (msg, cap) = (to_wide("The Default (Global) profile cannot be removed."), to_wide("Notice"));
                    unsafe {
                        MessageBoxW(self.hwnd, msg.as_ptr(), cap.as_ptr(), MB_OK | MB_ICONWARNING);
                    }
                    return;
                }
                let (msg, cap) = (to_wide(&format!("Remove profile '{}'?", name)), to_wide("Confirm"));
                if unsafe { MessageBoxW(self.hwnd, msg.as_ptr(), cap.as_ptr(), MB_YESNO | MB_ICONQUESTION) } == IDYES {
                    if let Ok(mut c) = self.cfg.write() {
                        if self.selected_profile_idx < c.profiles.len() {
                            c.profiles.remove(self.selected_profile_idx);
                        }
                    }
                    self.selected_profile_idx = self.selected_profile_idx.saturating_sub(1);
                    self.sync_profile_buttons_from_cfg();
                    self.save_current_config();
                    self.invalidate();
                }
            }
            HitTarget::ButtonDropdown(idx) => {
                let mut vals: Vec<String> = ACTION_PRESETS.iter().map(|s| (*s).to_string()).collect();
                let current = self
                    .button_selections
                    .get(idx)
                    .cloned()
                    .unwrap_or_else(|| ACTION_PRESETS[0].to_string());
                if !current.is_empty() && !vals.contains(&current) {
                    vals.insert(0, current.clone());
                }
                show_dark_dropdown(self.hwnd, rect, vals, current, DropdownKind::Button(idx));
            }
            HitTarget::ApplyRemapBtn => {
                let sels = self.button_selections.clone();
                let p_idx = self.selected_profile_idx;
                self.update_cfg(Some(TabId::Remap), |c| {
                    if let Some(prof) = c.profiles.get_mut(p_idx) {
                        for (i, &b_key) in BUTTON_KEYS.iter().enumerate() {
                            if let Some(val) = sels.get(i) {
                                prof.buttons.insert(b_key.to_string(), val.clone());
                            }
                        }
                    }
                });
                self.remap_dirty = false;
            }
            HitTarget::ResetDefaultsBtn => {
                let (msg, cap) = (
                    to_wide("Reset all profiles, remaps, superpowers, scroll dynamics, KVM settings, and game settings to factory defaults?"),
                    to_wide("Reset Defaults"),
                );
                if unsafe { MessageBoxW(self.hwnd, msg.as_ptr(), cap.as_ptr(), MB_YESNO | MB_ICONQUESTION) } == IDYES {
                    let def = AppConfig::default();
                    let def_inertia = def.modules.smooth_scroll.inertia_factor;
                    let def_hold = def.modules.device_switcher.hold_threshold_ms;
                    let def_af = def.general.auto_follow_profile_in_gui;
                    self.update_cfg(Some(TabId::Remap), |c| *c = def);
                    self.selected_profile_idx = 0;
                    self.remap_dirty = false;
                    self.devices_dirty = false;
                    self.games_dirty = false;
                    self.auto_follow_app = def_af;
                    self.scroll_inertia = def_inertia;
                    self.device_hold_ms = def_hold;
                    self.sync_profile_buttons_from_cfg();
                    self.sync_native_edits_from_cfg();
                    self.hook.sync_kvm();
                    self.hook.sync_game_cursor();
                    self.invalidate();
                }
            }
            HitTarget::FeatureToggle(idx) => {
                self.update_cfg(None, |c| {
                    if let Some(flag) = c.feature_flag_mut(idx) {
                        *flag = !*flag;
                    }
                });
                if idx == 8 {
                    self.hook.sync_kvm();
                    self.invalidate();
                }
            }
            HitTarget::GeneralToggle(kind) => {
                self.update_cfg(None, |c| match kind {
                    GeneralToggleKind::StartWithWindows => {
                        c.general.start_with_windows = !c.general.start_with_windows;
                    }
                    GeneralToggleKind::MinimizeToTray => {
                        c.general.minimize_to_tray_on_close = !c.general.minimize_to_tray_on_close;
                    }
                    GeneralToggleKind::NotifyDeviceSwitch => {
                        c.general.notify_on_device_switch = !c.general.notify_on_device_switch;
                    }
                    GeneralToggleKind::GameAutoBypass => {
                        c.general.game_auto_bypass = !c.general.game_auto_bypass;
                    }
                    GeneralToggleKind::WindowResize => {
                        c.modules.anywhere_window_drag.resize_enabled =
                            !c.modules.anywhere_window_drag.resize_enabled;
                    }
                });
                if matches!(kind, GeneralToggleKind::GameAutoBypass) {
                    self.hook.sync_game_cursor();
                }
            }
            HitTarget::SmartHoldStep(delta) => {
                self.update_cfg(None, |c| {
                    let cur = c.modules.smart_remap.hold_threshold_ms as i64;
                    c.modules.smart_remap.hold_threshold_ms = (cur + delta).clamp(100, 1500) as u64;
                });
            }
            HitTarget::VolStep(delta) => {
                self.update_cfg(None, |c| {
                    let cur = c.modules.taskbar_scroll_volume.volume_step as i32;
                    c.modules.taskbar_scroll_volume.volume_step = (cur + delta).clamp(1, 10) as u32;
                });
            }
            HitTarget::ShakeStep(delta) => {
                self.update_cfg(None, |c| {
                    let cur = c.modules.shake_spotlight.threshold_px;
                    c.modules.shake_spotlight.threshold_px = (cur + delta).clamp(30, 200);
                });
            }
            HitTarget::ScrollFreeSpinToggle => {
                self.update_cfg(None, |c| {
                    c.modules.smooth_scroll.free_spin_simulation =
                        !c.modules.smooth_scroll.free_spin_simulation;
                });
            }
            HitTarget::ScrollReverseToggle => {
                self.update_cfg(None, |c| {
                    c.modules.smooth_scroll.reverse_direction =
                        !c.modules.smooth_scroll.reverse_direction;
                });
            }
            HitTarget::ScrollInertiaSlider => self.begin_slider_drag(ActiveSlider::ScrollInertia, x),
            HitTarget::SaveScrollBtn => {
                let inertia = self.scroll_inertia;
                self.update_cfg(Some(TabId::Scroll), |c| {
                    c.modules.smooth_scroll.inertia_factor = inertia;
                });
            }
            HitTarget::AutoDetectBtn => self.start_auto_detect(),
            HitTarget::PingBtn(idx) => self.start_ping(idx),
            HitTarget::DeviceHoldSlider => self.begin_slider_drag(ActiveSlider::DeviceHold, x),
            HitTarget::SaveDevicesBtn => {
                let triples: Vec<(String, String, u16)> = (0..DEVICE_SLOTS)
                    .map(|i| {
                        let name = Self::read_edit_text(self.edit_dev_names[i]).trim().to_string();
                        let ip = Self::read_edit_text(self.edit_dev_ips[i]).trim().to_string();
                        let port = Self::read_edit_text(self.edit_dev_ports[i])
                            .trim()
                            .parse::<u16>()
                            .ok()
                            .filter(|&p| p > 0)
                            .unwrap_or(KVM_DEFAULT_PORT);
                        (name, ip, port)
                    })
                    .collect();
                let pairing_key = Self::read_edit_text(self.edit_pairing_key).trim().to_string();
                let hold_ms = self.device_hold_ms;
                self.update_cfg(Some(TabId::Devices), |c| {
                    for (i, (name, ip, port)) in triples.into_iter().enumerate() {
                        if let Some(dev) = c.modules.device_switcher.devices.get_mut(i) {
                            dev.name = name;
                            dev.ip = ip;
                            dev.port = port;
                        }
                    }
                    c.modules.device_switcher.pairing_key = pairing_key;
                    c.modules.device_switcher.hold_threshold_ms = hold_ms;
                });
                self.hook.sync_kvm();
                self.devices_dirty = false;
                self.invalidate();
            }
            HitTarget::GameCursorToggle => {
                self.update_cfg(None, |c| {
                    c.modules.game_cursor.enabled = !c.modules.game_cursor.enabled;
                });
                self.hook.sync_game_cursor();
            }
            HitTarget::GameCursorScopeDropdown => {
                let always = self.cfg.read().map(|c| c.modules.game_cursor.always_on).unwrap_or(false);
                let cur = if always { "Always On (All Apps)" } else { "Blacklisted Games Only" }.to_string();
                let items = vec!["Blacklisted Games Only".into(), "Always On (All Apps)".into()];
                show_dark_dropdown(self.hwnd, rect, items, cur, DropdownKind::GameCursorScope);
            }
            HitTarget::GameCursorPosDropdown => {
                let mode = self.cfg.read().map(|c| c.modules.game_cursor.position_mode.clone()).unwrap_or_default();
                let cur = if mode == "center" { "Center Screen Crosshair" } else { "Follow Mouse Cursor" }.to_string();
                let items = vec!["Follow Mouse Cursor".into(), "Center Screen Crosshair".into()];
                show_dark_dropdown(self.hwnd, rect, items, cur, DropdownKind::GameCursorPos);
            }
            HitTarget::GameCursorModelDropdown => {
                let cur = self.cfg.read().map(|c| c.modules.game_cursor.model.clone()).unwrap_or_default();
                let items: Vec<String> = GAME_CURSOR_MODELS.iter().map(|s| (*s).to_string()).collect();
                show_dark_dropdown(self.hwnd, rect, items, cur, DropdownKind::GameCursorModel);
            }
            HitTarget::GameCursorColorDropdown => {
                let cur = self.cfg.read().map(|c| c.modules.game_cursor.color_name.clone()).unwrap_or_default();
                let items: Vec<String> = GAME_CURSOR_COLORS.iter().map(|&(n, _)| n.to_string()).collect();
                show_dark_dropdown(self.hwnd, rect, items, cur, DropdownKind::GameCursorColor);
            }
            HitTarget::GameCursorSizeDropdown => {
                let cur = self
                    .cfg
                    .read()
                    .map(|c| game_cursor_size_label(c.modules.game_cursor.size_px).to_string())
                    .unwrap_or_else(|_| "Medium (34px)".into());
                let items: Vec<String> = GAME_CURSOR_SIZES.iter().map(|&(n, _)| n.to_string()).collect();
                show_dark_dropdown(self.hwnd, rect, items, cur, DropdownKind::GameCursorSize);
            }
            HitTarget::SaveGamesBtn => {
                let lines: Vec<String> = Self::read_edit_text(self.edit_blacklist)
                    .lines()
                    .map(|l| l.trim().to_lowercase())
                    .filter(|l| !l.is_empty())
                    .collect();
                self.update_cfg(Some(TabId::Games), |c| c.general.game_blacklist = lines);
                self.hook.sync_game_cursor();
                self.games_dirty = false;
            }
        }
    }

    fn apply_auto_profile_update(&mut self, prof_name: &str, proc_name: &str) {
        self.live_proc_name = proc_name.to_string();
        if self.auto_follow_app && !self.remap_dirty {
            let found_idx = self
                .cfg
                .read()
                .ok()
                .and_then(|c| c.profiles.iter().position(|p| p.name == prof_name));
            if let Some(idx) = found_idx {
                if self.selected_profile_idx != idx {
                    self.selected_profile_idx = idx;
                    self.sync_profile_buttons_from_cfg();
                }
            }
        }
        self.invalidate();
    }
}

// =============================================================================
// CUSTOM APPLE DARK POPUP DROPDOWN
// =============================================================================
#[derive(Clone, Copy)]
enum DropdownKind {
    Profile,
    Button(usize),
    GameCursorScope,
    GameCursorPos,
    GameCursorModel,
    GameCursorColor,
    GameCursorSize,
}

struct DropdownPopupState {
    hwnd: HWND,
    owner: HWND,
    items: Vec<String>,
    selected: String,
    kind: DropdownKind,
    scroll_idx: usize,
    max_visible: usize,
    item_h: i32,
    wheel_accum: i32,
    hover_idx: Option<usize>,
    font: HFONT,
}

impl DropdownPopupState {
    fn hit_row(&self, y: i32) -> Option<usize> {
        if y < 2 {
            return None;
        }
        let rel = ((y - 2) / self.item_h) as usize;
        let abs = self.scroll_idx + rel;
        (rel < self.max_visible && abs < self.items.len()).then_some(abs)
    }
}

fn show_dark_dropdown(
    owner: HWND,
    anchor_client_rc: RECT,
    items: Vec<String>,
    selected: String,
    kind: DropdownKind,
) {
    let scale = get_dpi_scale();
    let item_h = (30.0 * scale).round() as i32;
    let max_visible = items.len().min(12).max(1);
    let pop_w = (anchor_client_rc.right - anchor_client_rc.left).max((220.0 * scale) as i32);
    let pop_h = (max_visible as i32) * item_h + 4;

    let mut pt = POINT {
        x: anchor_client_rc.left,
        y: anchor_client_rc.bottom + 2,
    };
    unsafe {
        ClientToScreen(owner, &mut pt);
        let hmon = MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST);
        let sh = if !hmon.is_null() {
            let mut mi: MONITORINFO = std::mem::zeroed();
            mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(hmon, &mut mi) != 0 {
                mi.rcWork.bottom
            } else {
                GetSystemMetrics(SM_CYSCREEN)
            }
        } else {
            GetSystemMetrics(SM_CYSCREEN)
        };
        if pt.y + pop_h > sh - 16 {
            let mut top_pt = POINT {
                x: anchor_client_rc.left,
                y: anchor_client_rc.top - pop_h - 2,
            };
            ClientToScreen(owner, &mut top_pt);
            pt.y = top_pt.y.max(8);
        }

        let prev = DROPDOWN_STATE.with(|c| c.borrow_mut().take());
        if let Some(old) = prev {
            if !old.hwnd.is_null() {
                DestroyWindow(old.hwnd);
            }
            if !old.font.is_null() {
                DeleteObject(old.font);
            }
        }

        register_wnd_class("OmniMouseDarkDropdownCls", dropdown_wnd_proc, IDC_HAND);
        let hinst = GetModuleHandleW(std::ptr::null());
        let cls = to_wide("OmniMouseDarkDropdownCls");
        let font = create_ui_font("Segoe UI Variable Text", (9.5 * 1.333 * scale).round() as i32, false);

        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            cls.as_ptr(),
            std::ptr::null(),
            WS_POPUP,
            pt.x,
            pt.y,
            pop_w,
            pop_h,
            owner,
            std::ptr::null_mut(),
            hinst,
            std::ptr::null(),
        );

        let cur_idx = items.iter().position(|s| s == &selected).unwrap_or(0);
        let init_scroll = cur_idx
            .saturating_sub(max_visible / 2)
            .min(items.len().saturating_sub(max_visible));

        DROPDOWN_STATE.with(|c| {
            *c.borrow_mut() = Some(DropdownPopupState {
                hwnd,
                owner,
                items,
                selected,
                kind,
                scroll_idx: init_scroll,
                max_visible,
                item_h,
                wheel_accum: 0,
                hover_idx: None,
                font,
            });
        });

        SetWindowPos(hwnd, HWND_TOPMOST, pt.x, pt.y, pop_w, pop_h, SWP_SHOWWINDOW);
        SetForegroundWindow(hwnd);
        SetFocus(hwnd);
    }
}

unsafe extern "system" fn dropdown_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ACTIVATE => {
            if (wparam & 0xFFFF) == 0 {
                DestroyWindow(hwnd);
            }
            0
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam >> 16) as u16) as i16 as i32;
            with_dropdown(|st| {
                st.wheel_accum += delta;
                let step_rows = st.wheel_accum / 60;
                if step_rows != 0 {
                    st.wheel_accum %= 60;
                    let max_scroll = st.items.len().saturating_sub(st.max_visible);
                    if step_rows > 0 {
                        st.scroll_idx = st.scroll_idx.saturating_sub(step_rows as usize);
                    } else {
                        st.scroll_idx = (st.scroll_idx + (-step_rows) as usize).min(max_scroll);
                    }
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
            });
            0
        }
        WM_MOUSEMOVE => {
            let y = lparam_pt(lparam).1;
            with_dropdown(|st| {
                let idx = st.hit_row(y);
                if st.hover_idx != idx {
                    st.hover_idx = idx;
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
            });
            0
        }
        WM_LBUTTONDOWN => {
            let y = lparam_pt(lparam).1;
            let chosen = with_dropdown(|st| {
                st.hit_row(y).map(|abs| (st.owner, st.kind, st.items[abs].clone()))
            })
            .flatten();
            DestroyWindow(hwnd);
            if let Some((owner, kind, val)) = chosen {
                match kind {
                    DropdownKind::Profile => {
                        with_app(|app| {
                            let idx = app
                                .cfg
                                .read()
                                .ok()
                                .and_then(|cfg| cfg.profiles.iter().position(|p| p.name == val));
                            if let Some(i) = idx {
                                app.auto_follow_app = false;
                                app.selected_profile_idx = i;
                                app.sync_profile_buttons_from_cfg();
                                app.invalidate();
                            }
                        });
                    }
                    DropdownKind::Button(b_idx) => {
                        if val == "Custom Keystroke..." {
                            show_custom_keystroke_dialog(owner, b_idx);
                        } else {
                            with_app(|app| {
                                if b_idx < app.button_selections.len() {
                                    app.button_selections[b_idx] = val;
                                    app.remap_dirty = true;
                                    app.invalidate();
                                }
                            });
                        }
                    }
                    DropdownKind::GameCursorScope => {
                        with_app(|app| {
                            let always = val == "Always On (All Apps)";
                            app.update_cfg(None, |c| c.modules.game_cursor.always_on = always);
                            app.hook.sync_game_cursor();
                        });
                    }
                    DropdownKind::GameCursorPos => {
                        with_app(|app| {
                            let mode = if val == "Center Screen Crosshair" { "center" } else { "follow" };
                            app.update_cfg(None, |c| c.modules.game_cursor.position_mode = mode.into());
                            app.hook.sync_game_cursor();
                        });
                    }
                    DropdownKind::GameCursorModel => {
                        with_app(|app| {
                            app.update_cfg(None, |c| c.modules.game_cursor.model = val);
                            app.hook.sync_game_cursor();
                        });
                    }
                    DropdownKind::GameCursorColor => {
                        with_app(|app| {
                            app.update_cfg(None, |c| c.modules.game_cursor.color_name = val);
                            app.hook.sync_game_cursor();
                        });
                    }
                    DropdownKind::GameCursorSize => {
                        with_app(|app| {
                            let sz = GAME_CURSOR_SIZES
                                .iter()
                                .find(|&&(n, _)| n == val)
                                .map(|&(_, px)| px)
                                .unwrap_or(34);
                            app.update_cfg(None, |c| c.modules.game_cursor.size_px = sz);
                            app.hook.sync_game_cursor();
                        });
                    }
                }
            }
            0
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut client_rc: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut client_rc);
            let (w, h) = (client_rc.right - client_rc.left, client_rc.bottom - client_rc.top);

            with_double_buffer(hdc, w, h, |mem_dc| {
                fill_solid(mem_dc, client_rc, HEX_BG_DROPDOWN_MENU);
                with_dropdown(|st| {
                    for row in 0..st.max_visible {
                        let abs = st.scroll_idx + row;
                        if abs >= st.items.len() {
                            break;
                        }
                        let item_rc = rc(2, 2 + (row as i32) * st.item_h, w - 2, 2 + ((row as i32) + 1) * st.item_h);
                        if st.hover_idx == Some(abs) {
                            fill_solid(mem_dc, item_rc, HEX_ACCENT_BLUE);
                        } else if st.items[abs] == st.selected {
                            fill_solid(mem_dc, item_rc, HEX_BG_CARD_ROW);
                        }
                        draw_text(
                            mem_dc,
                            &st.items[abs],
                            rc(item_rc.left + 12, item_rc.top, item_rc.right - 12, item_rc.bottom),
                            st.font,
                            HEX_TEXT_PRIMARY,
                            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                        );
                    }
                });
                frame_solid(mem_dc, client_rc, HEX_BORDER_CARD);
            });

            EndPaint(hwnd, &ps);
            0
        }
        WM_DESTROY => {
            DROPDOWN_STATE.with(|c| {
                if let Some(st) = c.borrow_mut().take() {
                    if !st.font.is_null() {
                        DeleteObject(st.font);
                    }
                }
            });
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

// =============================================================================
// DARK MODAL DIALOG (New Profile / Custom Keystroke)
// =============================================================================
#[derive(Clone, Copy)]
enum DialogKind {
    NewProfile,
    EditProfile(usize),
    CustomKeystroke(usize),
}

struct ModalDialogState {
    hwnd: HWND,
    owner: HWND,
    kind: DialogKind,
    edit1: HWND,
    edit2: HWND,
    ok_rc: RECT,
    cancel_rc: RECT,
    hover_ok: bool,
    hover_cancel: bool,
    font_title: HFONT,
    font_label: HFONT,
    brush_input: HBRUSH,
    error_msg: String,
}

fn create_edit_ctrl(
    parent: HWND,
    hinst: windows_sys::Win32::Foundation::HINSTANCE,
    style: u32,
    box_rc: RECT,
    id: isize,
    font: HFONT,
) -> HWND {
    let cls = to_wide("EDIT");
    unsafe {
        let hwnd = CreateWindowExW(
            0,
            cls.as_ptr(),
            std::ptr::null(),
            WS_CHILD | WS_TABSTOP | style,
            box_rc.left,
            box_rc.top,
            box_rc.right - box_rc.left,
            box_rc.bottom - box_rc.top,
            parent,
            id as _,
            hinst,
            std::ptr::null(),
        );
        SendMessageW(hwnd, WM_SETFONT, font as usize, 1);
        hwnd
    }
}

fn show_new_profile_dialog(owner: HWND) {
    show_modal_dialog(owner, DialogKind::NewProfile, "", "");
}

fn show_edit_profile_dialog(owner: HWND, prof_idx: usize, cur_name: &str, cur_proc: &str) {
    show_modal_dialog(owner, DialogKind::EditProfile(prof_idx), cur_name, cur_proc);
}

fn show_custom_keystroke_dialog(owner: HWND, button_idx: usize) {
    show_modal_dialog(owner, DialogKind::CustomKeystroke(button_idx), "", "");
}

fn show_modal_dialog(owner: HWND, kind: DialogKind, prefill1: &str, prefill2: &str) {
    let scale = get_dpi_scale();
    let w = (420.0 * scale).round() as i32;
    let h = match kind {
        DialogKind::NewProfile | DialogKind::EditProfile(_) => (255.0 * scale).round() as i32,
        DialogKind::CustomKeystroke(_) => (205.0 * scale).round() as i32,
    };

    unsafe {
        register_wnd_class("OmniMouseDarkDialogCls", dialog_wnd_proc, IDC_ARROW);
        let hinst = GetModuleHandleW(std::ptr::null());
        let cls = to_wide("OmniMouseDarkDialogCls");
        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        let title = to_wide(match kind {
            DialogKind::NewProfile => "New Application Profile",
            DialogKind::EditProfile(_) => "Edit Application Profile",
            DialogKind::CustomKeystroke(_) => "Custom Keystroke",
        });

        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST,
            cls.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPEDWINDOW & !(0x00010000 | 0x00020000 | 0x00040000),
            (sw - w) / 2,
            (sh - h) / 2,
            w,
            h,
            owner,
            std::ptr::null_mut(),
            hinst,
            std::ptr::null(),
        );
        apply_windows_dark_titlebar(hwnd);

        let font_title = create_ui_font("Segoe UI Variable Text", (10.0 * 1.333 * scale).round() as i32, true);
        let font_label = create_ui_font("Segoe UI Variable Text", (9.5 * 1.333 * scale).round() as i32, false);

        let mut cr: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut cr);
        let cw = cr.right - cr.left;
        let ch = cr.bottom - cr.top;
        let pad = (20.0 * scale).round() as i32;
        let eh = (24.0 * scale).round() as i32;
        let edit_style = WS_VISIBLE | (ES_AUTOHSCROLL as u32);

        let y1 = (48.0 * scale).round() as i32;
        let edit1 = create_edit_ctrl(hwnd, hinst, edit_style, rc(pad + 6, y1, cw - pad - 6, y1 + eh), 3001, font_label);
        if !prefill1.is_empty() {
            SetWindowTextW(edit1, to_wide(prefill1).as_ptr());
        }
        let edit2 = if matches!(kind, DialogKind::NewProfile | DialogKind::EditProfile(_)) {
            let y2 = (116.0 * scale).round() as i32;
            let e2 = create_edit_ctrl(hwnd, hinst, edit_style, rc(pad + 6, y2, cw - pad - 6, y2 + eh), 3002, font_label);
            if !prefill2.is_empty() {
                SetWindowTextW(e2, to_wide(prefill2).as_ptr());
            }
            e2
        } else {
            std::ptr::null_mut()
        };

        let btn_w = (96.0 * scale).round() as i32;
        let btn_h = (30.0 * scale).round() as i32;
        let btn_y = ch - pad - btn_h;
        let ok_rc = rc(cw - pad - btn_w, btn_y, cw - pad, btn_y + btn_h);
        let gap = (10.0 * scale).round() as i32;
        let cancel_rc = rc(ok_rc.left - gap - btn_w, btn_y, ok_rc.left - gap, btn_y + btn_h);
        let brush_input = CreateSolidBrush(hex_to_colorref(HEX_BG_INPUT));

        DIALOG_STATE.with(|c| {
            *c.borrow_mut() = Some(ModalDialogState {
                hwnd,
                owner,
                kind,
                edit1,
                edit2,
                ok_rc,
                cancel_rc,
                hover_ok: false,
                hover_cancel: false,
                font_title,
                font_label,
                brush_input,
                error_msg: String::new(),
            });
        });

        EnableWindow(owner, 0);
        ShowWindow(hwnd, SW_SHOW);
        SetFocus(edit1);
    }
}

fn paint_dialog_field(hdc: HDC, scale: f32, pad: i32, cw: i32, label_top: f32, label: &str, font: HFONT) {
    let sc = |v: f32| (v * scale).round() as i32;
    draw_text(hdc, label, rc(pad, sc(label_top), cw - pad, sc(label_top + 22.0)), font, HEX_TEXT_PRIMARY, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    box_solid(hdc, rc(pad, sc(label_top + 24.0), cw - pad, sc(label_top + 56.0)), HEX_BG_INPUT, HEX_BORDER_CARD);
}

unsafe extern "system" fn dialog_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CTLCOLOREDIT => {
            let hdc = wparam as HDC;
            SetTextColor(hdc, hex_to_colorref(HEX_TEXT_PRIMARY));
            SetBkColor(hdc, hex_to_colorref(HEX_BG_INPUT));
            with_dialog(|s| s.brush_input as LRESULT).unwrap_or(0)
        }
        WM_MOUSEMOVE => {
            let (x, y) = lparam_pt(lparam);
            with_dialog(|s| {
                let h_ok = pt_in_rect(x, y, s.ok_rc);
                let h_can = pt_in_rect(x, y, s.cancel_rc);
                if h_ok != s.hover_ok || h_can != s.hover_cancel {
                    s.hover_ok = h_ok;
                    s.hover_cancel = h_can;
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
                if h_ok || h_can {
                    SetCursor(LoadCursorW(std::ptr::null_mut(), IDC_HAND));
                }
            });
            0
        }
        WM_LBUTTONDOWN => {
            let (x, y) = lparam_pt(lparam);
            let action = with_dialog(|s| {
                if pt_in_rect(x, y, s.ok_rc) {
                    let v1 = AppUiState::read_edit_text(s.edit1).trim().to_string();
                    let v2 = if !s.edit2.is_null() {
                        AppUiState::read_edit_text(s.edit2).trim().to_string()
                    } else {
                        String::new()
                    };
                    Some((true, s.owner, s.kind, v1, v2))
                } else if pt_in_rect(x, y, s.cancel_rc) {
                    Some((false, s.owner, s.kind, String::new(), String::new()))
                } else {
                    None
                }
            })
            .flatten();

            if let Some((is_ok, owner, kind, v1, v2)) = action {
                if is_ok && matches!(kind, DialogKind::CustomKeystroke(_)) && !is_valid_custom_keystroke(&v1) {
                    with_dialog(|s| {
                        s.error_msg = if v1.is_empty() {
                            "Enter a keystroke combo (e.g. Ctrl+Shift+K, Alt+F4).".into()
                        } else {
                            "Unrecognized key. Try e.g. Ctrl+Shift+K, Alt+F4, Win+Tab, F1-F12.".into()
                        };
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                        SetFocus(s.edit1);
                    });
                    return 0;
                }
                if is_ok && matches!(kind, DialogKind::NewProfile | DialogKind::EditProfile(_)) && v1.is_empty() {
                    with_dialog(|s| {
                        s.error_msg = "Profile name cannot be empty.".into();
                        InvalidateRect(hwnd, std::ptr::null(), 0);
                        SetFocus(s.edit1);
                    });
                    return 0;
                }
                EnableWindow(owner, 1);
                DestroyWindow(hwnd);
                SetForegroundWindow(owner);
                if is_ok {
                    with_app(|app| match kind {
                        DialogKind::NewProfile => {
                            let proc = if v2.is_empty() { "*".to_string() } else { v2 };
                            let new_idx = app
                                .cfg
                                .write()
                                .map(|mut cfg| {
                                    let mut unique_name = v1.clone();
                                    let mut n = 2usize;
                                    while cfg.profiles.iter().any(|p| p.name.eq_ignore_ascii_case(&unique_name)) {
                                        unique_name = format!("{} ({})", v1, n);
                                        n += 1;
                                    }
                                    cfg.profiles.push(Profile {
                                        name: unique_name.clone(),
                                        process: proc,
                                        description: format!("Custom profile for {}", unique_name),
                                        buttons: default_passthrough_buttons(),
                                    });
                                    cfg.profiles.len() - 1
                                })
                                .unwrap_or(0);
                            app.auto_follow_app = false;
                            app.selected_profile_idx = new_idx;
                            app.sync_profile_buttons_from_cfg();
                            app.save_current_config();
                            app.invalidate();
                        }
                        DialogKind::EditProfile(p_idx) => {
                            let proc = if v2.is_empty() { "*".to_string() } else { v2 };
                            if let Ok(mut cfg) = app.cfg.write() {
                                let dup = cfg
                                    .profiles
                                    .iter()
                                    .enumerate()
                                    .any(|(i, p)| i != p_idx && p.name.eq_ignore_ascii_case(&v1));
                                let final_name = if dup { format!("{} (Edit)", v1) } else { v1 };
                                if let Some(prof) = cfg.profiles.get_mut(p_idx) {
                                    prof.name = final_name;
                                    prof.process = if p_idx == 0 { "*".to_string() } else { proc };
                                }
                            }
                            app.save_current_config();
                            app.invalidate();
                        }
                        DialogKind::CustomKeystroke(b_idx) => {
                            if b_idx < app.button_selections.len() {
                                app.button_selections[b_idx] = format!("Custom ({})", v1);
                                app.remap_dirty = true;
                                app.invalidate();
                            }
                        }
                    });
                }
            }
            0
        }
        WM_CLOSE => {
            if let Some(o) = with_dialog(|s| s.owner) {
                EnableWindow(o, 1);
                SetForegroundWindow(o);
            }
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            DIALOG_STATE.with(|c| {
                if let Some(s) = c.borrow_mut().take() {
                    if !s.owner.is_null() {
                        EnableWindow(s.owner, 1);
                    }
                    DeleteObject(s.font_title);
                    DeleteObject(s.font_label);
                    DeleteObject(s.brush_input);
                }
            });
            0
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut client_rc: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut client_rc);
            SetBkMode(hdc, TRANSPARENT as i32);
            fill_solid(hdc, client_rc, HEX_BG_WINDOW);

            let scale = get_dpi_scale();
            let pad = (20.0 * scale).round() as i32;
            let cw = client_rc.right - client_rc.left;

            with_dialog(|s| {
                match s.kind {
                    DialogKind::NewProfile | DialogKind::EditProfile(_) => {
                        paint_dialog_field(hdc, scale, pad, cw, 20.0, "Application Profile Name (e.g. Photoshop):", s.font_title);
                        paint_dialog_field(hdc, scale, pad, cw, 88.0, "Target Process or title:Match (e.g. code.exe or title:Figma):", s.font_title);
                    }
                    DialogKind::CustomKeystroke(_) => {
                        paint_dialog_field(hdc, scale, pad, cw, 20.0, "Enter Keystroke Combo (e.g. Ctrl+Shift+K, Alt+F4):", s.font_title);
                    }
                }
                if !s.error_msg.is_empty() {
                    let err_top = if matches!(s.kind, DialogKind::CustomKeystroke(_)) { 84.0 } else { 150.0 };
                    let sc = |v: f32| (v * scale).round() as i32;
                    draw_text(
                        hdc,
                        &s.error_msg,
                        rc(pad, sc(err_top), cw - pad, sc(err_top + 26.0)),
                        s.font_label,
                        HEX_ACCENT_RED,
                        DT_LEFT | DT_VCENTER | DT_WORDBREAK,
                    );
                }

                box_solid(hdc, s.cancel_rc, if s.hover_cancel { 0x34343B } else { 0x28282E }, HEX_BORDER_CARD);
                draw_text(hdc, "Cancel", s.cancel_rc, s.font_title, HEX_TEXT_PRIMARY, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

                fill_solid(hdc, s.ok_rc, if s.hover_ok { HEX_ACCENT_BLUE_HOVER } else { HEX_ACCENT_BLUE });
                let ok_lbl = match s.kind {
                    DialogKind::NewProfile => "Create",
                    DialogKind::EditProfile(_) => "Save",
                    DialogKind::CustomKeystroke(_) => "Set",
                };
                draw_text(hdc, ok_lbl, s.ok_rc, s.font_title, HEX_TEXT_PRIMARY, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            });

            EndPaint(hwnd, &ps);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

// =============================================================================
// DRAWING HELPERS
// =============================================================================
fn pt_in_rect(x: i32, y: i32, rect: RECT) -> bool {
    x >= rect.left && x <= rect.right && y >= rect.top && y <= rect.bottom
}

fn draw_card_box(hdc: HDC, rect: RECT) {
    box_solid(hdc, rect, HEX_BG_CARD, HEX_BORDER_CARD);
}

fn measure_text_width(hdc: HDC, text: &str, font: HFONT) -> i32 {
    let w: Vec<u16> = text.encode_utf16().collect();
    if w.is_empty() {
        return 0;
    }
    unsafe {
        let old = SelectObject(hdc, font);
        let mut sz: SIZE = std::mem::zeroed();
        GetTextExtentPoint32W(hdc, w.as_ptr(), w.len() as i32, &mut sz);
        SelectObject(hdc, old);
        sz.cx
    }
}

// =============================================================================
// MAIN WINDOW PROCEDURE & ENTRY
// =============================================================================
pub fn run_gui(cfg: Arc<RwLock<AppConfig>>, hook: Arc<MouseHookEngine>, osd: OSDManager) {
    let scale = get_dpi_scale();
    let win_w = (1000.0 * scale).round() as i32;
    let win_h = (720.0 * scale).round() as i32;

    let hinst = unsafe { GetModuleHandleW(std::ptr::null()) };
    let cls_name = to_wide("OmniMouseStudioMainCls");
    let win_title = to_wide("OmniMouse Studio");

    unsafe {
        register_wnd_class("OmniMouseStudioMainCls", main_wnd_proc, IDC_ARROW);

        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        let x = ((sw - win_w) / 2).max(CW_USEDEFAULT.min(40));
        let y = ((sh - win_h) / 2).max(30);

        let hwnd = CreateWindowExW(
            0,
            cls_name.as_ptr(),
            win_title.as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            x,
            y,
            win_w,
            win_h,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinst,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            return;
        }

        apply_windows_dark_titlebar(hwnd);

        let fonts = FontPack::new(scale);
        let brush_input = CreateSolidBrush(hex_to_colorref(HEX_BG_INPUT));

        // Create hidden native dark EDIT controls for Devices & Games tabs
        let mut edit_dev_names = [std::ptr::null_mut(); DEVICE_SLOTS];
        let mut edit_dev_ips = [std::ptr::null_mut(); DEVICE_SLOTS];
        let mut edit_dev_ports = [std::ptr::null_mut(); DEVICE_SLOTS];
        for i in 0..DEVICE_SLOTS {
            edit_dev_names[i] = create_edit_ctrl(
                hwnd,
                hinst,
                ES_AUTOHSCROLL as u32,
                rc(0, 0, 100, 22),
                ID_EDIT_DEV_NAME_BASE + i as isize,
                fonts.label,
            );
            edit_dev_ips[i] = create_edit_ctrl(
                hwnd,
                hinst,
                ES_AUTOHSCROLL as u32,
                rc(0, 0, 100, 22),
                ID_EDIT_DEV_IP_BASE + i as isize,
                fonts.label,
            );
            edit_dev_ports[i] = create_edit_ctrl(
                hwnd,
                hinst,
                (ES_AUTOHSCROLL as u32) | (ES_NUMBER as u32),
                rc(0, 0, 60, 22),
                ID_EDIT_DEV_PORT_BASE + i as isize,
                fonts.label,
            );
        }

        let edit_pairing_key = create_edit_ctrl(
            hwnd,
            hinst,
            ES_AUTOHSCROLL as u32,
            rc(0, 0, 140, 22),
            ID_EDIT_PAIRING_KEY,
            fonts.label,
        );

        let edit_blacklist = create_edit_ctrl(
            hwnd,
            hinst,
            WS_VSCROLL | (ES_MULTILINE as u32) | (ES_WANTRETURN as u32),
            rc(0, 0, 200, 150),
            ID_EDIT_BLACKLIST,
            fonts.code,
        );

        let tray = TrayIcon::add(hwnd);
        let (big_icon, big_icon_owned) = load_app_hicon(true);
        let sm_icon = tray.hicon();
        if !sm_icon.is_null() {
            SendMessageW(hwnd, WM_SETICON, 0, sm_icon as isize);
        }
        if !big_icon.is_null() {
            SendMessageW(hwnd, WM_SETICON, 1, big_icon as isize);
        }

        let (auto_follow, scroll_inertia, device_hold_ms) = cfg
            .read()
            .map(|c| {
                (
                    c.general.auto_follow_profile_in_gui,
                    c.modules.smooth_scroll.inertia_factor,
                    c.modules.device_switcher.hold_threshold_ms,
                )
            })
            .unwrap_or((true, 0.88, 260));

        let local_ips = get_local_ips();
        let primary_ip = local_ips.first().cloned().unwrap_or_else(|| "127.0.0.1".into());
        let hostname = get_hostname();

        let pending_profile: Arc<std::sync::Mutex<Option<PendingProfileUpdate>>> =
            Arc::new(std::sync::Mutex::new(None));
        let pp_for_hook = Arc::clone(&pending_profile);
        let hwnd_usize = hwnd as usize;
        hook.set_on_profile_change(Arc::new(move |prof, proc_name| {
            if let Ok(mut g) = pp_for_hook.lock() {
                *g = Some(PendingProfileUpdate {
                    profile_name: prof.name,
                    proc_name,
                });
            }
            PostMessageW(hwnd_usize as HWND, WM_PROFILE_AUTO_UPDATE, 0, 0);
        }));

        let cur_proc = hook.current_proc_name();
        let mut ui = AppUiState {
            hwnd,
            scale,
            fonts,
            brush_input,
            cfg,
            hook,
            osd: osd.clone(),
            tray: Some(tray),
            big_icon,
            big_icon_owned,
            active_tab: TabId::Remap,
            selected_profile_idx: 0,
            button_selections: Vec::new(),
            remap_dirty: false,
            auto_follow_app: auto_follow,
            live_proc_name: cur_proc,
            scroll_inertia,
            wheel_accum: 0,
            local_hostname: hostname,
            local_primary_ip: primary_ip,
            device_hold_ms,
            ping_states: [PingState::Idle; DEVICE_SLOTS],
            is_scanning: false,
            devices_dirty: false,
            games_dirty: false,
            edit_dev_names,
            edit_dev_ips,
            edit_dev_ports,
            edit_pairing_key,
            edit_blacklist,
            scroll_y: 0,
            content_height: 700,
            viewport_height: win_h,
            hits: Vec::new(),
            row_hovers: Vec::new(),
            hovered_target: None,
            hovered_row_id: None,
            tracking_mouse: false,
            dragging_slider: ActiveSlider::None,
            slider_track_rect: std::mem::zeroed(),
            save_flash_tab: None,
            pending_profile,
            pending_pings: Arc::new(std::sync::Mutex::new(Vec::new())),
            pending_discover: Arc::new(std::sync::Mutex::new(None)),
        };
        ui.sync_profile_buttons_from_cfg();
        ui.sync_native_edits_from_cfg();

        APP_STATE.with(|c| {
            *c.borrow_mut() = Some(ui);
        });

        osd.bind_host_hwnd(hwnd);
        SetTimer(hwnd, TIMER_TELEMETRY, 3500, None);
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        compress_process_memory();

        osd.show_toast(
            "OmniMouse Active",
            "100% Native Rust Engine | Close to hide to tray",
            1800,
        );

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            let active_dlg = DIALOG_STATE.with(|c| {
                c.try_borrow().ok().and_then(|g| g.as_ref().map(|d| d.hwnd))
            });
            if let Some(dhwnd) = active_dlg {
                if msg.message == WM_KEYDOWN
                    && (msg.hwnd == dhwnd
                        || (GetKeyState(VK_RETURN_KEY as i32) & 0x8000u16 as i16) != 0
                        || msg.wParam == VK_ESCAPE_KEY
                        || msg.wParam == VK_RETURN_KEY)
                {
                    if msg.wParam == VK_ESCAPE_KEY {
                        PostMessageW(dhwnd, WM_CLOSE, 0, 0);
                        continue;
                    }
                    if msg.wParam == VK_RETURN_KEY {
                        let ok_pt = DIALOG_STATE.with(|c| {
                            c.try_borrow()
                                .ok()
                                .and_then(|g| g.as_ref().map(|d| ((d.ok_rc.right + d.ok_rc.left) / 2, (d.ok_rc.bottom + d.ok_rc.top) / 2)))
                        });
                        if let Some((ox, oy)) = ok_pt {
                            let lp = ((oy as isize) << 16) | ((ox as isize) & 0xFFFF);
                            PostMessageW(dhwnd, WM_LBUTTONDOWN, 0, lp);
                            continue;
                        }
                    }
                }
                if IsDialogMessageW(dhwnd, &msg) != 0 {
                    continue;
                }
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

unsafe extern "system" fn main_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_GETMINMAXINFO => {
            if lparam != 0 {
                let scale = get_dpi_scale();
                let mmi = &mut *(lparam as *mut MINMAXINFO);
                mmi.ptMinTrackSize.x = (940.0 * scale).round() as i32;
                mmi.ptMinTrackSize.y = (660.0 * scale).round() as i32;
            }
            0
        }
        WM_SIZE => {
            InvalidateRect(hwnd, std::ptr::null(), 0);
            0
        }
        WM_DPICHANGED => {
            let new_dpi = (wparam & 0xFFFF) as f32;
            let new_scale = (new_dpi / 96.0).max(1.0);
            with_app(|app| {
                app.scale = new_scale;
                app.fonts = FontPack::new(new_scale);
                for &eh in app
                    .edit_dev_names
                    .iter()
                    .chain(app.edit_dev_ips.iter())
                    .chain(app.edit_dev_ports.iter())
                    .chain(std::iter::once(&app.edit_pairing_key))
                {
                    if !eh.is_null() {
                        SendMessageW(eh, WM_SETFONT, app.fonts.label as usize, 1);
                    }
                }
                if !app.edit_blacklist.is_null() {
                    SendMessageW(app.edit_blacklist, WM_SETFONT, app.fonts.code as usize, 1);
                }
            });
            if lparam != 0 {
                let suggested = &*(lparam as *const RECT);
                SetWindowPos(
                    hwnd,
                    std::ptr::null_mut(),
                    suggested.left,
                    suggested.top,
                    suggested.right - suggested.left,
                    suggested.bottom - suggested.top,
                    0x0014,
                );
            }
            InvalidateRect(hwnd, std::ptr::null(), 0);
            0
        }
        WM_CTLCOLOREDIT => {
            let hdc = wparam as HDC;
            SetTextColor(hdc, hex_to_colorref(HEX_TEXT_PRIMARY));
            SetBkColor(hdc, hex_to_colorref(HEX_BG_INPUT));
            with_app(|s| s.brush_input as LRESULT).unwrap_or(0)
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut rc: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut rc);
            with_app(|app| app.paint(hdc, rc));
            EndPaint(hwnd, &ps);
            0
        }
        WM_MOUSEMOVE => {
            let (x, y) = lparam_pt(lparam);
            with_app(|app| {
                if !app.tracking_mouse {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    TrackMouseEvent(&mut tme);
                    app.tracking_mouse = true;
                }

                if app.dragging_slider != ActiveSlider::None {
                    app.update_slider_from_x(x);
                    SetCursor(LoadCursorW(std::ptr::null_mut(), IDC_HAND));
                    return;
                }

                let new_hit = app.hits.iter().find(|h| pt_in_rect(x, y, h.rect)).map(|h| h.target.clone());
                let new_row = app.row_hovers.iter().find(|rh| pt_in_rect(x, y, rh.rect)).map(|rh| rh.id);

                if new_hit.is_some() {
                    SetCursor(LoadCursorW(std::ptr::null_mut(), IDC_HAND));
                } else {
                    SetCursor(LoadCursorW(std::ptr::null_mut(), IDC_ARROW));
                }

                if new_hit != app.hovered_target || new_row != app.hovered_row_id {
                    app.hovered_target = new_hit;
                    app.hovered_row_id = new_row;
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
            });
            0
        }
        WM_MOUSELEAVE => {
            with_app(|app| {
                app.tracking_mouse = false;
                if app.hovered_target.is_some() || app.hovered_row_id.is_some() {
                    app.hovered_target = None;
                    app.hovered_row_id = None;
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
            });
            0
        }
        WM_LBUTTONDOWN => {
            let (x, y) = lparam_pt(lparam);
            with_app(|app| app.handle_click(x, y));
            0
        }
        WM_LBUTTONUP | WM_CAPTURECHANGED => {
            with_app(|app| {
                if app.dragging_slider != ActiveSlider::None {
                    app.dragging_slider = ActiveSlider::None;
                    if msg == WM_LBUTTONUP {
                        ReleaseCapture();
                    }
                }
            });
            0
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam >> 16) as u16) as i16 as i32;
            with_app(|app| {
                let max_scroll = (app.content_height - app.viewport_height).max(0);
                if max_scroll > 0 {
                    app.wheel_accum += -delta;
                    let step = (app.wheel_accum * app.s(44)) / 120;
                    if step != 0 {
                        app.wheel_accum = (app.wheel_accum * app.s(44) - step * 120) / app.s(44).max(1);
                        let new_y = (app.scroll_y + step).clamp(0, max_scroll);
                        if new_y != app.scroll_y {
                            app.scroll_y = new_y;
                            InvalidateRect(hwnd, std::ptr::null(), 0);
                        }
                    }
                }
            });
            0
        }
        WM_TIMER => {
            if wparam == TIMER_TELEMETRY {
                compress_process_memory();
            } else if wparam == TIMER_SAVE_FLASH {
                KillTimer(hwnd, TIMER_SAVE_FLASH);
                with_app(|app| {
                    app.save_flash_tab = None;
                    app.invalidate();
                });
            }
            0
        }
        WM_OSD_DISPATCH => {
            with_app(|app| app.osd.process_pending());
            0
        }
        WM_PROFILE_AUTO_UPDATE => {
            with_app(|app| {
                if let Some(u) = app.pending_profile.lock().ok().and_then(|mut g| g.take()) {
                    app.apply_auto_profile_update(&u.profile_name, &u.proc_name);
                }
            });
            0
        }
        WM_PING_RESULT => {
            with_app(|app| {
                let results: Vec<(usize, bool)> = app
                    .pending_pings
                    .lock()
                    .map(|mut g| g.drain(..).collect())
                    .unwrap_or_default();
                for (idx, ok) in results {
                    if idx < DEVICE_SLOTS {
                        app.ping_states[idx] = if ok { PingState::Online } else { PingState::Offline };
                    }
                }
                app.invalidate();
            });
            0
        }
        WM_DISCOVER_DONE => {
            let peers_opt = with_app(|app| {
                app.is_scanning = false;
                let p = app.pending_discover.lock().ok().and_then(|mut g| g.take());
                if let Some(ref peers) = p {
                    for (p_idx, peer) in peers.iter().take(2).enumerate() {
                        let slot = p_idx + 1;
                        let wn = to_wide(&peer.name);
                        let wip = to_wide(&peer.ip);
                        SetWindowTextW(app.edit_dev_names[slot], wn.as_ptr());
                        SetWindowTextW(app.edit_dev_ips[slot], wip.as_ptr());
                        app.devices_dirty = true;
                        app.start_ping(slot);
                    }
                }
                InvalidateRect(hwnd, std::ptr::null(), 0);
                p
            })
            .flatten();
            if let Some(peers) = peers_opt {
                let cap = to_wide("Device Discovery");
                let msg = if !peers.is_empty() {
                    to_wide(&format!(
                        "Successfully discovered {} OmniMouse device(s)!\nTarget IPs have been auto-filled.",
                        peers.len()
                    ))
                } else {
                    to_wide(
                        "No other OmniMouse devices responded to auto-discovery.\n\n\
                        Quick Setup Tips:\n\
                        1. Wi-Fi: Ensure OmniMouse is running on the other PC and connected to the same Wi-Fi.\n\
                        2. Bluetooth PAN (No Router): Pair both PCs via Windows Bluetooth, then in ncpa.cpl right-click device > Connect using > Direct connection (PAN).\n\
                        3. You can also manually type the second PC's IP address above.",
                    )
                };
                MessageBoxW(hwnd, msg.as_ptr(), cap.as_ptr(), MB_OK | MB_ICONINFORMATION);
            }
            0
        }
        WM_TRAY_ICON => {
            let ev = (lparam & 0xFFFF) as u32;
            match ev {
                WM_LBUTTONUP | WM_LBUTTONDBLCLK => {
                    ShowWindow(hwnd, SW_RESTORE);
                    SetForegroundWindow(hwnd);
                }
                WM_RBUTTONUP => {
                    TrayIcon::show_context_menu(hwnd);
                }
                _ => {}
            }
            0
        }
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as isize;
            let code = ((wparam >> 16) & 0xFFFF) as u32;
            if code == 0x0300 {
                // EN_CHANGE on child edit controls
                with_app(|app| {
                    if id == ID_EDIT_BLACKLIST {
                        app.games_dirty = true;
                    } else if id == ID_EDIT_PAIRING_KEY
                        || (ID_EDIT_DEV_NAME_BASE..ID_EDIT_DEV_NAME_BASE + 3).contains(&id)
                        || (ID_EDIT_DEV_IP_BASE..ID_EDIT_DEV_IP_BASE + 3).contains(&id)
                        || (ID_EDIT_DEV_PORT_BASE..ID_EDIT_DEV_PORT_BASE + 3).contains(&id)
                    {
                        app.devices_dirty = true;
                    }
                });
                return 0;
            }
            let id = id as usize;
            if id == ID_TRAY_SHOW {
                ShowWindow(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
                return 0;
            } else if id == ID_TRAY_QUIT {
                with_app(|app| {
                    app.hook.stop();
                    if let Some(ref mut t) = app.tray {
                        t.remove();
                    }
                });
                DestroyWindow(hwnd);
                return 0;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_CLOSE => {
            let minimize_to_tray = with_app(|app| {
                app.cfg.read().ok().map(|c| c.general.minimize_to_tray_on_close)
            })
            .flatten()
            .unwrap_or(true);
            if minimize_to_tray {
                // Hide to system tray & compress memory to < 1 MB
                ShowWindow(hwnd, SW_HIDE);
                compress_process_memory();
            } else {
                DestroyWindow(hwnd);
            }
            0
        }
        WM_DESTROY => {
            APP_STATE.with(|c| {
                if let Some(mut app) = c.borrow_mut().take() {
                    app.hook.stop();
                    if let Some(ref mut t) = app.tray {
                        t.remove();
                    }
                    if app.big_icon_owned && !app.big_icon.is_null() {
                        DestroyIcon(app.big_icon);
                    }
                    DeleteObject(app.brush_input);
                }
            });
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
