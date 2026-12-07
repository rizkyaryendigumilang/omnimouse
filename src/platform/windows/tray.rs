//! OmniMouse - Native Windows System Tray Integration (100% Rust Win32)
//! Generates a crisp 32x32 minimalist mouse icon and manages Shell_NotifyIconW.

use crate::config::to_wide;
use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::Graphics::Gdi::{
    CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, DestroyIcon, DestroyMenu, GetCursorPos,
    GetSystemMetrics, LoadImageW, PostMessageW, SetForegroundWindow, TrackPopupMenu, HICON,
    ICONINFO, IMAGE_ICON, LR_DEFAULTCOLOR, LR_SHARED, MF_STRING, SM_CXICON, SM_CXSMICON,
    SM_CYICON, SM_CYSMICON, TPM_BOTTOMALIGN, TPM_LEFTALIGN, WM_APP, WM_NULL,
};

pub const WM_TRAY_ICON: u32 = WM_APP + 100;
pub const ID_TRAY_SHOW: usize = 4001;
pub const ID_TRAY_QUIT: usize = 4002;

/// Creates a crisp 32x32 ARGB mouse icon (white rounded outline + Apple blue scroll wheel)
pub fn create_mouse_hicon() -> HICON {
    const W: i32 = 32;
    const H: i32 = 32;
    let mut pixels = vec![0u32; (W * H) as usize];

    let set_px = |buf: &mut [u32], x: i32, y: i32, argb: u32| {
        if x >= 0 && x < W && y >= 0 && y < H {
            buf[(y * W + x) as usize] = argb;
        }
    };

    // Draw minimalist rounded mouse silhouette (x: 7..=24, y: 4..=27, radius 7)
    for y in 4..=27 {
        for x in 7..=24 {
            let cx = if x < 14 {
                14.0
            } else if x > 17 {
                17.0
            } else {
                x as f32
            };
            let cy = if y < 11 {
                11.0
            } else if y > 20 {
                20.0
            } else {
                y as f32
            };
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            let dist = (dx * dx + dy * dy).sqrt();
            // Outline ring of radius ~7, thickness ~2px
            if dist >= 5.3 && dist <= 7.4 {
                set_px(&mut pixels, x, y, 0xFFFFFFFF);
            } else if dist < 5.3 {
                // Dark subtle fill so icon is crisp on both light and dark taskbars
                set_px(&mut pixels, x, y, 0xE6141416);
            }
        }
    }

    // Apple Blue scroll wheel accent (#0A84FF)
    for y in 8..=14 {
        set_px(&mut pixels, 15, y, 0xFF0A84FF);
        set_px(&mut pixels, 16, y, 0xFF0A84FF);
    }

    unsafe {
        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = W;
        bmi.bmiHeader.biHeight = -H; // top-down DIB
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;

        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let hbm_color = CreateDIBSection(
            std::ptr::null_mut(),
            &bmi,
            DIB_RGB_COLORS,
            &mut bits,
            std::ptr::null_mut(),
            0,
        );
        if !hbm_color.is_null() && !bits.is_null() {
            std::ptr::copy_nonoverlapping(
                pixels.as_ptr(),
                bits as *mut u32,
                pixels.len(),
            );
        }

        let mask_bytes = vec![0u8; ((W * H) / 8) as usize];
        let hbm_mask = CreateBitmap(W, H, 1, 1, mask_bytes.as_ptr() as *const _);

        let ii = ICONINFO {
            fIcon: 1,
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: hbm_mask,
            hbmColor: hbm_color,
        };
        let hicon = CreateIconIndirect(&ii);

        if !hbm_color.is_null() {
            DeleteObject(hbm_color);
        }
        if !hbm_mask.is_null() {
            DeleteObject(hbm_mask);
        }
        hicon
    }
}

pub fn load_app_hicon(big: bool) -> (HICON, bool) {
    unsafe {
        let hinst = GetModuleHandleW(std::ptr::null());
        let w = GetSystemMetrics(if big { SM_CXICON } else { SM_CXSMICON });
        let h = GetSystemMetrics(if big { SM_CYICON } else { SM_CYSMICON });
        let res = LoadImageW(
            hinst,
            1usize as *const u16,
            IMAGE_ICON,
            w,
            h,
            LR_DEFAULTCOLOR | LR_SHARED,
        );
        if !res.is_null() {
            return (res as HICON, false);
        }
    }
    (create_mouse_hicon(), true)
}

pub struct TrayIcon {
    hwnd: HWND,
    hicon: HICON,
    owned_hicon: bool,
    added: bool,
}

impl TrayIcon {
    pub fn add(hwnd: HWND) -> Self {
        let (hicon, owned_hicon) = load_app_hicon(false);
        let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = 1;
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.uCallbackMessage = WM_TRAY_ICON;
        nid.hIcon = hicon;

        let tip = to_wide("OmniMouse - All-in-One Utility");
        let len = tip.len().min(nid.szTip.len());
        nid.szTip[..len].copy_from_slice(&tip[..len]);

        let ok = unsafe { Shell_NotifyIconW(NIM_ADD, &nid) != 0 };
        Self {
            hwnd,
            hicon,
            owned_hicon,
            added: ok,
        }
    }

    pub fn hicon(&self) -> HICON {
        self.hicon
    }

    pub fn show_context_menu(hwnd: HWND) {
        unsafe {
            let hmenu = CreatePopupMenu();
            if hmenu.is_null() {
                return;
            }
            let show_txt = to_wide("Buka OmniMouse Studio");
            let quit_txt = to_wide("Keluar (Quit)");
            AppendMenuW(hmenu, MF_STRING, ID_TRAY_SHOW, show_txt.as_ptr());
            AppendMenuW(hmenu, MF_STRING, ID_TRAY_QUIT, quit_txt.as_ptr());

            let mut pt: POINT = std::mem::zeroed();
            GetCursorPos(&mut pt);
            SetForegroundWindow(hwnd);
            TrackPopupMenu(
                hmenu,
                TPM_LEFTALIGN | TPM_BOTTOMALIGN,
                pt.x,
                pt.y,
                0,
                hwnd,
                std::ptr::null(),
            );
            PostMessageW(hwnd, WM_NULL, 0, 0);
            DestroyMenu(hmenu);
        }
    }

    pub fn remove(&mut self) {
        if self.added {
            unsafe {
                let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
                nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
                nid.hWnd = self.hwnd;
                nid.uID = 1;
                Shell_NotifyIconW(NIM_DELETE, &nid);
            }
            self.added = false;
        }
        if self.owned_hicon && !self.hicon.is_null() {
            unsafe {
                DestroyIcon(self.hicon);
            }
            self.hicon = std::ptr::null_mut();
        }
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        self.remove();
    }
}
