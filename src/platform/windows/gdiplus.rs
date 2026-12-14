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
#[derive(Copy, Clone)]
pub struct GpPointF {
    pub x: f32,
    pub y: f32,
}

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
    fn GdipDrawLine(
        graphics: GpGraphics,
        pen: GpPen,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
    ) -> GpStatus;
    fn GdipFillPolygon(
        graphics: GpGraphics,
        brush: GpBrush,
        points: *const GpPointF,
        count: i32,
        fill_mode: i32,
    ) -> GpStatus;
    fn GdipDrawPolygon(
        graphics: GpGraphics,
        pen: GpPen,
        points: *const GpPointF,
        count: i32,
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

    pub fn draw_line(&self, x1: f32, y1: f32, x2: f32, y2: f32, argb_color: u32, pen_width: f32) {
        unsafe {
            let mut pen: GpPen = std::ptr::null_mut();
            if GdipCreatePen1(argb_color, pen_width, UNIT_PIXEL, &mut pen) == 0 && !pen.is_null() {
                GdipDrawLine(self.ptr, pen, x1, y1, x2, y2);
                GdipDeletePen(pen);
            }
        }
    }

    pub fn fill_polygon(&self, pts: &[GpPointF], argb_color: u32) {
        if pts.len() < 3 {
            return;
        }
        unsafe {
            let mut brush: GpBrush = std::ptr::null_mut();
            if GdipCreateSolidFill(argb_color, &mut brush) == 0 && !brush.is_null() {
                GdipFillPolygon(self.ptr, brush, pts.as_ptr(), pts.len() as i32, 0);
                GdipDeleteBrush(brush);
            }
        }
    }

    pub fn draw_polygon(&self, pts: &[GpPointF], argb_color: u32, pen_width: f32) {
        if pts.len() < 3 {
            return;
        }
        unsafe {
            let mut pen: GpPen = std::ptr::null_mut();
            if GdipCreatePen1(argb_color, pen_width, UNIT_PIXEL, &mut pen) == 0 && !pen.is_null() {
                GdipDrawPolygon(self.ptr, pen, pts.as_ptr(), pts.len() as i32);
                GdipDeletePen(pen);
            }
        }
    }
}

pub fn cursor_overlay_canvas(size_px: i32) -> i32 {
    size_px.clamp(16, 64) + 16
}

pub fn cursor_overlay_hotspot(model: &str, size_px: i32) -> (i32, i32) {
    let canvas = cursor_overlay_canvas(size_px);
    if model == "Classic Arrow" {
        (8, 8)
    } else {
        (canvas / 2, canvas / 2)
    }
}

/// Renders one of the 6 Game Bypass cursor models at hotspot `(hx, hy)` (or centered when `preview` is true).
pub fn draw_cursor_model(
    g: &Graphics,
    hx: f32,
    hy: f32,
    size: f32,
    model: &str,
    color_rgb: u32,
    preview: bool,
) {
    // Non-black outline so LWA_COLORKEY (0x000000) keeps borders opaque on light & dark game scenes
    const OUTLINE: u32 = 0xFF0A0A0E;
    let fg = rgb_to_argb(color_rgb);
    let s = size.clamp(16.0, 64.0);

    match model {
        "Classic Arrow" => {
            let ox = if preview { hx - s * 0.28 } else { hx };
            let oy = if preview { hy - s * 0.36 } else { hy };
            let pts = [
                GpPointF { x: ox, y: oy },
                GpPointF { x: ox, y: oy + s * 0.86 },
                GpPointF { x: ox + s * 0.22, y: oy + s * 0.65 },
                GpPointF { x: ox + s * 0.40, y: oy + s * 0.96 },
                GpPointF { x: ox + s * 0.53, y: oy + s * 0.90 },
                GpPointF { x: ox + s * 0.35, y: oy + s * 0.59 },
                GpPointF { x: ox + s * 0.62, y: oy + s * 0.57 },
            ];
            g.fill_polygon(&pts, fg);
            g.draw_polygon(&pts, OUTLINE, (s * 0.065).clamp(1.4, 2.6));
        }
        "Precision Cross" | "Cross + Dot" => {
            let arm = s * 0.44;
            let gap = (s * 0.13).max(3.5);
            let out_w = (s * 0.12).clamp(3.0, 4.8);
            let fg_w = (s * 0.065).clamp(1.6, 2.8);
            for (x1, y1, x2, y2) in [
                (hx - arm, hy, hx - gap, hy),
                (hx + gap, hy, hx + arm, hy),
                (hx, hy - arm, hx, hy - gap),
                (hx, hy + gap, hx, hy + arm),
            ] {
                g.draw_line(x1, y1, x2, y2, OUTLINE, out_w);
                g.draw_line(x1, y1, x2, y2, fg, fg_w);
            }
            if model == "Cross + Dot" {
                let r = (s * 0.09).clamp(2.2, 4.0);
                g.fill_ellipse(hx - r - 1.0, hy - r - 1.0, (r + 1.0) * 2.0, (r + 1.0) * 2.0, OUTLINE);
                g.fill_ellipse(hx - r, hy - r, r * 2.0, r * 2.0, fg);
            }
        }
        "Neon Dot" => {
            let ring_r = s * 0.28;
            let dot_r = (s * 0.14).clamp(3.0, 6.5);
            g.draw_ellipse(
                hx - ring_r,
                hy - ring_r,
                ring_r * 2.0,
                ring_r * 2.0,
                0x80000000 | (color_rgb & 0x00FFFFFF),
                (s * 0.08).clamp(2.0, 3.4),
            );
            g.fill_ellipse(hx - dot_r - 1.3, hy - dot_r - 1.3, (dot_r + 1.3) * 2.0, (dot_r + 1.3) * 2.0, OUTLINE);
            g.fill_ellipse(hx - dot_r, hy - dot_r, dot_r * 2.0, dot_r * 2.0, fg);
        }
        "Circle Ring" => {
            let r = s * 0.36;
            let out_w = (s * 0.12).clamp(3.0, 4.8);
            let fg_w = (s * 0.065).clamp(1.6, 2.8);
            g.draw_ellipse(hx - r, hy - r, r * 2.0, r * 2.0, OUTLINE, out_w);
            g.draw_ellipse(hx - r, hy - r, r * 2.0, r * 2.0, fg, fg_w);
            let dot_r = (s * 0.075).clamp(2.0, 3.4);
            g.fill_ellipse(hx - dot_r - 1.0, hy - dot_r - 1.0, (dot_r + 1.0) * 2.0, (dot_r + 1.0) * 2.0, OUTLINE);
            g.fill_ellipse(hx - dot_r, hy - dot_r, dot_r * 2.0, dot_r * 2.0, fg);
        }
        "Tactical Chevron" => {
            let ay = if preview { hy - s * 0.22 } else { hy };
            let span_x = s * 0.36;
            let span_y = s * 0.36;
            let out_w = (s * 0.14).clamp(3.2, 5.2);
            let fg_w = (s * 0.075).clamp(1.8, 3.0);
            g.draw_line(hx - span_x, ay + span_y, hx, ay, OUTLINE, out_w);
            g.draw_line(hx, ay, hx + span_x, ay + span_y, OUTLINE, out_w);
            g.draw_line(hx - span_x, ay + span_y, hx, ay, fg, fg_w);
            g.draw_line(hx, ay, hx + span_x, ay + span_y, fg, fg_w);
            let dot_r = (s * 0.07).clamp(1.8, 3.0);
            g.fill_ellipse(hx - dot_r - 1.0, ay + span_y * 0.45 - dot_r - 1.0, (dot_r + 1.0) * 2.0, (dot_r + 1.0) * 2.0, OUTLINE);
            g.fill_ellipse(hx - dot_r, ay + span_y * 0.45 - dot_r, dot_r * 2.0, dot_r * 2.0, fg);
        }
        _ => {
            let r = s * 0.14;
            g.fill_ellipse(hx - r - 1.0, hy - r - 1.0, (r + 1.0) * 2.0, (r + 1.0) * 2.0, OUTLINE);
            g.fill_ellipse(hx - r, hy - r, r * 2.0, r * 2.0, fg);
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
