//! Lightweight native GDI+ wrapper for razor-sharp anti-aliased vector rendering
//! (AppleToggle pills, circular thumbs, rounded badges, sliders, and Spotlight rings).

use crate::config::to_wide;
use std::ffi::c_void;
use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreateSolidBrush, DeleteDC,
    DeleteObject, DrawTextW, FillRect, FrameRect, SelectObject, SetBkMode, SetTextColor,
    CLEARTYPE_QUALITY, DEFAULT_CHARSET, DEFAULT_PITCH, DT_NOPREFIX, FF_SWISS, FW_BOLD, FW_NORMAL,
    HDC, HFONT, OUT_DEFAULT_PRECIS, SRCCOPY, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, LoadCursorW, LoadImageW, RegisterClassExW, HICON, IMAGE_ICON,
    LR_DEFAULTCOLOR, LR_SHARED, SM_CXICON, SM_CXSMICON, SM_CYICON, SM_CYSMICON, WNDCLASSEXW,
};

type GpStatus = i32;
type GpGraphics = *mut c_void;
type GpBrush = *mut c_void;
type GpPen = *mut c_void;
type GpPath = *mut c_void;

#[repr(C)]
struct GdiplusStartupInput {
    gdiplus_version: u32,
    debug_event_callback: *const c_void,
    suppress_background_thread: i32,
    suppress_external_codecs: i32,
}

#[link(name = "gdiplus")]
extern "system" {
    fn GdiplusStartup(
        token: *mut usize,
        input: *const GdiplusStartupInput,
        output: *mut c_void,
    ) -> GpStatus;
    fn GdiplusShutdown(token: usize);

    fn GdipCreateFromHDC(hdc: HDC, graphics: *mut GpGraphics) -> GpStatus;
    fn GdipDeleteGraphics(graphics: GpGraphics) -> GpStatus;
    fn GdipSetSmoothingMode(graphics: GpGraphics, smoothing_mode: i32) -> GpStatus;
    fn GdipSetPixelOffsetMode(graphics: GpGraphics, pixel_offset_mode: i32) -> GpStatus;

    fn GdipCreateSolidFill(color: u32, brush: *mut GpBrush) -> GpStatus;
    fn GdipDeleteBrush(brush: GpBrush) -> GpStatus;

    fn GdipCreatePen1(color: u32, width: f32, unit: i32, pen: *mut GpPen) -> GpStatus;
    fn GdipDeletePen(pen: GpPen) -> GpStatus;

    fn GdipFillEllipse(
        graphics: GpGraphics,
        brush: GpBrush,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    ) -> GpStatus;
    fn GdipDrawEllipse(
        graphics: GpGraphics,
        pen: GpPen,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    ) -> GpStatus;

    fn GdipCreatePath(fill_mode: i32, path: *mut GpPath) -> GpStatus;
    fn GdipDeletePath(path: GpPath) -> GpStatus;
    fn GdipAddPathArc(
        path: GpPath,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        start_angle: f32,
        sweep_angle: f32,
    ) -> GpStatus;
    fn GdipClosePathFigure(path: GpPath) -> GpStatus;
    fn GdipFillPath(graphics: GpGraphics, brush: GpBrush, path: GpPath) -> GpStatus;
}

const SMOOTHING_MODE_HIGH_QUALITY: i32 = 4;
const PIXEL_OFFSET_MODE_HIGH_QUALITY: i32 = 4;
const UNIT_PIXEL: i32 = 2;

pub struct GdiplusGuard {
    token: usize,
}

impl GdiplusGuard {
    pub fn new() -> Self {
        let mut token: usize = 0;
        let input = GdiplusStartupInput {
            gdiplus_version: 1,
            debug_event_callback: std::ptr::null(),
            suppress_background_thread: 0,
            suppress_external_codecs: 0,
        };
        unsafe {
            GdiplusStartup(&mut token, &input, std::ptr::null_mut());
        }
        Self { token }
    }
}

impl Drop for GdiplusGuard {
    fn drop(&mut self) {
        if self.token != 0 {
            unsafe {
                GdiplusShutdown(self.token);
            }
        }
    }
}

#[inline]
pub const fn rc(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
    RECT {
        left,
        top,
        right,
        bottom,
    }
}

#[inline]
pub const fn hex_to_colorref(hex: u32) -> COLORREF {
    let r = (hex >> 16) & 0xFF;
    let g = (hex >> 8) & 0xFF;
    let b = hex & 0xFF;
    r | (g << 8) | (b << 16)
}

#[inline]
pub const fn lparam_pt(lparam: LPARAM) -> (i32, i32) {
    ((lparam & 0xFFFF) as i16 as i32, ((lparam >> 16) & 0xFFFF) as i16 as i32)
}

pub fn box_solid(hdc: HDC, rect: RECT, fill: u32, border: u32) {
    fill_solid(hdc, rect, fill);
    frame_solid(hdc, rect, border);
}

pub fn fill_solid(hdc: HDC, rect: RECT, hex: u32) {
    unsafe {
        let br = CreateSolidBrush(hex_to_colorref(hex));
        FillRect(hdc, &rect, br);
        DeleteObject(br);
    }
}

pub fn frame_solid(hdc: HDC, rect: RECT, hex: u32) {
    unsafe {
        let br = CreateSolidBrush(hex_to_colorref(hex));
        FrameRect(hdc, &rect, br);
        DeleteObject(br);
    }
}

pub fn draw_text(hdc: HDC, text: &str, mut rect: RECT, font: HFONT, hex_color: u32, flags: u32) {
    let w = to_wide(text);
    unsafe {
        let old = SelectObject(hdc, font);
        SetTextColor(hdc, hex_to_colorref(hex_color));
        DrawTextW(hdc, w.as_ptr(), -1, &mut rect, flags | DT_NOPREFIX);
        SelectObject(hdc, old);
    }
}

pub fn create_ui_font(face: &str, px: i32, bold: bool) -> HFONT {
    let wface = to_wide(face);
    unsafe {
        CreateFontW(
            -px,
            0,
            0,
            0,
            if bold { FW_BOLD as i32 } else { FW_NORMAL as i32 },
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            0,
            CLEARTYPE_QUALITY as u32,
            (DEFAULT_PITCH | FF_SWISS) as u32,
            wface.as_ptr(),
        )
    }
}

pub fn with_double_buffer<F: FnOnce(HDC)>(hdc: HDC, w: i32, h: i32, draw: F) {
    unsafe {
        let mem_dc = CreateCompatibleDC(hdc);
        let bmp = CreateCompatibleBitmap(hdc, w, h);
        let old_bmp = SelectObject(mem_dc, bmp);
        SetBkMode(mem_dc, TRANSPARENT as i32);
        draw(mem_dc);
        BitBlt(hdc, 0, 0, w, h, mem_dc, 0, 0, SRCCOPY);
        SelectObject(mem_dc, old_bmp);
        DeleteObject(bmp);
        DeleteDC(mem_dc);
    }
}

pub fn register_wnd_class(
    name: &str,
    wnd_proc: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
    cursor_id: *const u16,
) {
    let cname = to_wide(name);
    unsafe {
        let hinst = GetModuleHandleW(std::ptr::null());
        let load_ico = |cx_id, cy_id| {
            LoadImageW(
                hinst,
                1usize as *const u16,
                IMAGE_ICON,
                GetSystemMetrics(cx_id),
                GetSystemMetrics(cy_id),
                LR_DEFAULTCOLOR | LR_SHARED,
            ) as HICON
        };
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: load_ico(SM_CXICON, SM_CYICON),
            hCursor: LoadCursorW(std::ptr::null_mut(), cursor_id),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: cname.as_ptr(),
            hIconSm: load_ico(SM_CXSMICON, SM_CYSMICON),
        };
        RegisterClassExW(&wc);
    }
}

#[inline]
pub const fn rgb_to_argb(rgb: u32) -> u32 {
    // Converts 0xRRGGBB to 0xFFRRGGBB
    0xFF000000 | (rgb & 0x00FFFFFF)
}

pub struct Graphics {
    ptr: GpGraphics,
}

impl Graphics {
    pub fn from_hdc(hdc: HDC) -> Option<Self> {
        let mut ptr: GpGraphics = std::ptr::null_mut();
        unsafe {
            if GdipCreateFromHDC(hdc, &mut ptr) == 0 && !ptr.is_null() {
                GdipSetSmoothingMode(ptr, SMOOTHING_MODE_HIGH_QUALITY);
                GdipSetPixelOffsetMode(ptr, PIXEL_OFFSET_MODE_HIGH_QUALITY);
                return Some(Self { ptr });
            }
        }
        None
    }

    fn make_rounded_rect_path(x: f32, y: f32, w: f32, h: f32, radius: f32) -> GpPath {
        let r = radius.min(w * 0.5).min(h * 0.5).max(0.5);
        let d = r * 2.0;
        let mut path: GpPath = std::ptr::null_mut();
        unsafe {
            if GdipCreatePath(0, &mut path) == 0 && !path.is_null() {
                GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
                GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
                GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
                GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
                GdipClosePathFigure(path);
            }
        }
        path
    }

    pub fn fill_rounded_rect(&self, x: f32, y: f32, w: f32, h: f32, radius: f32, argb_color: u32) {
        unsafe {
            let path = Self::make_rounded_rect_path(x, y, w, h, radius);
            if path.is_null() {
                return;
            }
            let mut brush: GpBrush = std::ptr::null_mut();
            if GdipCreateSolidFill(argb_color, &mut brush) == 0 && !brush.is_null() {
                GdipFillPath(self.ptr, brush, path);
                GdipDeleteBrush(brush);
            }
            GdipDeletePath(path);
        }
    }

    pub fn fill_ellipse(&self, x: f32, y: f32, w: f32, h: f32, argb_color: u32) {
        unsafe {
            let mut brush: GpBrush = std::ptr::null_mut();
            if GdipCreateSolidFill(argb_color, &mut brush) == 0 && !brush.is_null() {
                GdipFillEllipse(self.ptr, brush, x, y, w, h);
                GdipDeleteBrush(brush);
            }
        }
    }

    pub fn draw_ellipse(&self, x: f32, y: f32, w: f32, h: f32, argb_color: u32, pen_width: f32) {
        unsafe {
            let mut pen: GpPen = std::ptr::null_mut();
            if GdipCreatePen1(argb_color, pen_width, UNIT_PIXEL, &mut pen) == 0 && !pen.is_null() {
                GdipDrawEllipse(self.ptr, pen, x, y, w, h);
                GdipDeletePen(pen);
            }
        }
    }
}

impl Drop for Graphics {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            unsafe {
                GdipDeleteGraphics(self.ptr);
            }
        }
    }
}
