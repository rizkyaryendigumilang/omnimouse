//! Windows Native Platform Backend (Win32 + GDI+ + WH_MOUSE_LL + System Tray + OSD)

pub mod gdiplus;
pub mod gui;
pub mod hook;
pub mod osd;
pub mod tray;

use crate::config::{load_config, to_wide};
use gdiplus::GdiplusGuard;
use hook::MouseHookEngine;
use osd::OSDManager;
use std::sync::{Arc, RwLock};
use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, SetForegroundWindow, ShowWindow, SW_RESTORE,
};

pub fn run() {
    // 0. Enable Windows 10/11 Per-Monitor V2 High-DPI Awareness BEFORE any window creation
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    // 1. Single Instance Guard
    let mutex_name = to_wide("OmniMouse_Studio_v2");
    let _mutex_handle = unsafe {
        let h = CreateMutexW(std::ptr::null(), 0, mutex_name.as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let title = to_wide("OmniMouse Studio");
            let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
            if !hwnd.is_null() {
                ShowWindow(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
            }
            return;
        }
        h
    };

    // 2. Initialize GDI+ for anti-aliased vector rendering
    let _gdiplus = GdiplusGuard::new();

    // 3. Load persistent configuration (100% compatible with existing OmniMouse.json)
    let cfg = Arc::new(RwLock::new(load_config()));

    // 4. Initialize OSD Manager
    let osd = OSDManager::new();

    // 5. Start Low-Level Mouse Hook & KVM Engine
    let hook_engine = MouseHookEngine::new(Arc::clone(&cfg), osd.clone());
    hook_engine.start();

    // 6. Run native macOS Sequoia Dark GUI & System Tray message loop
    gui::run_gui(cfg, hook_engine, osd);
}
