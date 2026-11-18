"""
OmniMouse - Complete Flagship Windows Mouse Hook Engine
Fully implements all 9 Pillars of the Blueprint:
1. XMBC Profile-Aware Remap with 25+ Actions & Dual-Action Hold vs Tap
2. Kinetic Smooth Scroll with Inertia Physics & MagSpeed Free-Spin
3. 3-Device Screen Switcher (KVM Network Socket & OSD)
4. Anywhere Window Drag (Alt+LeftClick) & Anywhere Resize (Alt+RightClick)
5. 360° Drag Canvas Pan (Button 4 Drag for Figma & Excel)
6. Universal Meeting Mic Mute (Shift+MiddleClick)
7. Multi-Monitor Cursor Teleport (Ctrl+MiddleClick)
8. Logi AI Action Ring (Double-click Button 5)
9. Presentation Spotlight & Shake-to-Find
10. Title-Bar Middle-Click Always-on-Top & Taskbar Hover Volume
"""

import ctypes
from ctypes import wintypes
import time
import threading
import os
from network_kvm import KVMManager

# Win32 Constants
WH_MOUSE_LL = 14
WM_MOUSEMOVE = 0x0200
WM_LBUTTONDOWN = 0x0201
WM_LBUTTONUP = 0x0202
WM_RBUTTONDOWN = 0x0204
WM_RBUTTONUP = 0x0205
WM_MBUTTONDOWN = 0x0207
WM_MBUTTONUP = 0x0208
WM_MOUSEWHEEL = 0x020A
WM_XBUTTONDOWN = 0x020B
WM_XBUTTONUP = 0x020C

XBUTTON1 = 0x0001
XBUTTON2 = 0x0002

VK_MENU = 0x12
VK_SHIFT = 0x10
VK_CONTROL = 0x11
VK_VOLUME_MUTE = 0xAD
VK_VOLUME_DOWN = 0xAE
VK_VOLUME_UP = 0xAF
VK_MEDIA_NEXT_TRACK = 0xB0
VK_MEDIA_PREV_TRACK = 0xB1
VK_MEDIA_PLAY_PAUSE = 0xB3

HWND_TOPMOST = -1
HWND_NOTOPMOST = -2
SWP_NOMOVE = 0x0002
SWP_NOSIZE = 0x0001
SWP_NOZORDER = 0x0004
WS_EX_TOPMOST = 0x00000008

KEYEVENTF_KEYUP = 0x0002
MOUSEEVENTF_WHEEL = 0x0800
MOUSEEVENTF_HWHEEL = 0x01000

user32 = ctypes.windll.user32
kernel32 = ctypes.windll.kernel32

class POINT(ctypes.Structure):
    _fields_ = [("x", wintypes.LONG), ("y", wintypes.LONG)]

class RECT(ctypes.Structure):
    _fields_ = [("left", wintypes.LONG), ("top", wintypes.LONG), ("right", wintypes.LONG), ("bottom", wintypes.LONG)]

class MSLLHOOKSTRUCT(ctypes.Structure):
    _fields_ = [
        ("pt", POINT),
        ("mouseData", wintypes.DWORD),
        ("flags", wintypes.DWORD),
        ("time", wintypes.DWORD),
        ("dwExtraInfo", ctypes.c_ulonglong)
    ]

HOOKPROC = ctypes.WINFUNCTYPE(ctypes.c_longlong, ctypes.c_int, wintypes.WPARAM, ctypes.POINTER(MSLLHOOKSTRUCT))
MONITORENUMPROC = ctypes.WINFUNCTYPE(ctypes.c_bool, wintypes.HMONITOR, wintypes.HDC, ctypes.POINTER(RECT), wintypes.LPARAM)

# Set 64-bit safe prototypes
user32.SetWindowsHookExW.argtypes = [ctypes.c_int, HOOKPROC, wintypes.HINSTANCE, wintypes.DWORD]
user32.SetWindowsHookExW.restype = wintypes.HHOOK
user32.CallNextHookEx.argtypes = [wintypes.HHOOK, ctypes.c_int, wintypes.WPARAM, ctypes.POINTER(MSLLHOOKSTRUCT)]
user32.CallNextHookEx.restype = ctypes.c_longlong
user32.UnhookWindowsHookEx.argtypes = [wintypes.HHOOK]
user32.UnhookWindowsHookEx.restype = wintypes.BOOL


class KineticScrollEngine:
    """Simulates physical inertia wheel momentum with smooth micro-stepping."""
    def __init__(self):
        self.momentum = 0.0
        self.lock = threading.Lock()
        self.last_tick_time = 0.0
        self.running = True
        self.worker = threading.Thread(target=self._physics_loop, daemon=True)
        self.worker.start()

    def add_delta(self, raw_delta: int, free_spin: bool = True, friction: float = 0.88):
        now = time.time()
        dt = now - self.last_tick_time
        self.last_tick_time = now

        boost = 1.0
        if free_spin and dt < 0.045:
            # Rapid flick detected: free-spin momentum boost
            boost = 2.4

        with self.lock:
            # Cancel opposing momentum on reverse
            if (raw_delta > 0 and self.momentum < 0) or (raw_delta < 0 and self.momentum > 0):
                self.momentum = 0.0
            self.momentum += raw_delta * boost

    def _physics_loop(self):
        while self.running:
            time.sleep(0.009)  # ~110 FPS smooth stepping
            step = 0
            with self.lock:
                if abs(self.momentum) > 3.0:
                    step = int(self.momentum * 0.18)
                    if step == 0:
                        step = 1 if self.momentum > 0 else -1
                    self.momentum *= 0.89
                else:
                    self.momentum = 0.0

            if step != 0:
                user32.mouse_event(MOUSEEVENTF_WHEEL, 0, 0, step, 0)


class MouseHookEngine:
    def __init__(self, config_manager, osd_manager):
        self.cfg = config_manager
        self.osd = osd_manager
        self._hook = None
        self._hook_thread = None
        self._running = False

        # Fast process & profile cache
        self._cached_hwnd = None
        self._cached_hwnd_time = 0.0
        self._cached_proc_name = ""
        self.current_active_profile_name = "Default (Global)"
        self.current_proc_name = ""
        self.on_profile_change = None  # Callable[[dict, str], None]

        # Kinetic scroll instance
        self.kinetic_scroll = KineticScrollEngine()

        # KVM Manager instance
        self.kvm = KVMManager(port=15100, on_toast_callback=self.osd.show_toast)
        self.kvm.start_server()

        # Middle button tracking
        self.mbutton_down_time = 0
        self.mbutton_is_held = False
        self.mbutton_hold_timer = None
        self.current_device_selection = 0

        # Side button tracking
        self.xbutton1_down_time = 0
        self.xbutton2_down_time = 0
        self.last_button5_up_time = 0

        # Window drag / resize tracking
        self.is_alt_dragging = False
        self.alt_drag_hwnd = None
        self.alt_drag_start_pt = (0, 0)
        self.alt_drag_win_pt = (0, 0)

        self.is_alt_resizing = False
        self.alt_resize_hwnd = None
        self.alt_resize_start_pt = (0, 0)
        self.alt_resize_win_rect = (0, 0, 0, 0)

        # 360 Canvas Pan tracking
        self.is_canvas_panning = False
        self.pan_start_pt = (0, 0)

        # Mic mute status
        self.mic_is_muted = False

        # Shake-to-find tracking
        self.last_shake_pt = (0, 0)
        self.last_shake_dx = 0
        self.last_shake_time = 0
        self.shake_count = 0

        # Background active window / profile auto-adjust watcher thread
        self._monitor_running = True
        self._monitor_thread = threading.Thread(target=self._active_window_monitor_loop, daemon=True)
        self._monitor_thread.start()

    def start(self):
        if self._running:
            return
        self._running = True
        self._hook_thread = threading.Thread(target=self._run_hook_loop, daemon=True)
        self._hook_thread.start()

    def stop(self):
        self._running = False
        self._monitor_running = False
        self.kvm.stop()
        if self._hook:
            user32.UnhookWindowsHookEx(self._hook)
            self._hook = None

    def _active_window_monitor_loop(self):
        """Continuously monitors foreground app transitions for instantaneous profile auto-adjust."""
        while self._monitor_running:
            try:
                time.sleep(0.3)
                if not self._running:
                    continue
                cur_proc = self._get_active_process_name()
                self._check_profile_transition(cur_proc)
            except Exception:
                pass

    def _get_active_process_name(self, pt=None) -> str:
        try:
            hwnd = None
            if pt:
                # Check root window under pointer for multi-monitor cursor hover
                hwnd_pt = user32.WindowFromPoint(pt)
                if hwnd_pt:
                    hwnd = user32.GetAncestor(hwnd_pt, 2)  # GA_ROOT
            if not hwnd:
                hwnd = user32.GetForegroundWindow()
            if not hwnd:
                return ""

            # Check fast in-memory cache (250ms TTL per HWND)
            now = time.time()
            if hwnd == self._cached_hwnd and (now - self._cached_hwnd_time) < 0.25:
                return self._cached_proc_name

            pid = wintypes.DWORD()
            user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
            if not pid.value:
                return ""

            h_proc = kernel32.OpenProcess(0x1000, False, pid.value)
            if not h_proc:
                return ""

            buf = ctypes.create_unicode_buffer(512)
            size = wintypes.DWORD(512)
            kernel32.QueryFullProcessImageNameW(h_proc, 0, buf, ctypes.byref(size))
            kernel32.CloseHandle(h_proc)

            proc_name = os.path.basename(buf.value).lower()
            self._cached_hwnd = hwnd
            self._cached_hwnd_time = now
            self._cached_proc_name = proc_name
            return proc_name
        except Exception:
            return ""

    def _get_active_profile(self, cur_proc: str = None) -> dict:
        if cur_proc is None:
            cur_proc = self._get_active_process_name()
        profiles = self.cfg.get("profiles", [])
        if cur_proc:
            for p in profiles:
                proc_list = [x.strip().lower() for x in p.get("process", "").split(",") if x.strip()]
                if cur_proc in proc_list:
                    return p
        for p in profiles:
            if p.get("process", "").strip() == "*":
                return p
        return profiles[0] if profiles else {}

    def _check_profile_transition(self, cur_proc: str = None, pt=None):
        if cur_proc is None:
            cur_proc = self._get_active_process_name(pt)
        active_prof = self._get_active_profile(cur_proc)
        p_name = active_prof.get("name", "Default (Global)")
        if p_name != self.current_active_profile_name:
            old_name = self.current_active_profile_name
            self.current_active_profile_name = p_name
            self.current_proc_name = cur_proc
            if self.on_profile_change:
                try:
                    self.on_profile_change(active_prof, cur_proc)
                except Exception:
                    pass
            if self.cfg.get("general", {}).get("notify_on_profile_switch", True) and old_name != "":
                disp_proc = cur_proc.capitalize() if cur_proc else "Universal"
                self.osd.show_toast(f"Profile: {p_name}", f"Auto-adjusted for {disp_proc}", duration_ms=1300)

    def _execute_action(self, action_str: str):
        if not action_str or action_str.startswith("** No Change"):
            return False

        def worker():
            if "Volume Up" in action_str:
                user32.keybd_event(VK_VOLUME_UP, 0, 0, 0)
                user32.keybd_event(VK_VOLUME_UP, 0, KEYEVENTF_KEYUP, 0)
                return
            elif "Volume Down" in action_str:
                user32.keybd_event(VK_VOLUME_DOWN, 0, 0, 0)
                user32.keybd_event(VK_VOLUME_DOWN, 0, KEYEVENTF_KEYUP, 0)
                return
            elif "Mute Audio" in action_str:
                user32.keybd_event(VK_VOLUME_MUTE, 0, 0, 0)
                user32.keybd_event(VK_VOLUME_MUTE, 0, KEYEVENTF_KEYUP, 0)
                return
            elif "Play / Pause" in action_str:
                user32.keybd_event(VK_MEDIA_PLAY_PAUSE, 0, 0, 0)
                user32.keybd_event(VK_MEDIA_PLAY_PAUSE, 0, KEYEVENTF_KEYUP, 0)
                return
            elif "Next Track" in action_str:
                user32.keybd_event(VK_MEDIA_NEXT_TRACK, 0, 0, 0)
                user32.keybd_event(VK_MEDIA_NEXT_TRACK, 0, KEYEVENTF_KEYUP, 0)
                return
            elif "Prev Track" in action_str:
                user32.keybd_event(VK_MEDIA_PREV_TRACK, 0, 0, 0)
                user32.keybd_event(VK_MEDIA_PREV_TRACK, 0, KEYEVENTF_KEYUP, 0)
                return

            combo = action_str
            if "(" in action_str and ")" in action_str:
                combo = action_str[action_str.find("(")+1:action_str.find(")")]

            parts = [p.strip().lower() for p in combo.split("+")]
            keys_to_release = []

            vk_map = {
                "ctrl": 0x11, "shift": 0x10, "alt": 0x12, "win": 0x5B,
                "enter": 0x0D, "return": 0x0D, "space": 0x20, "esc": 0x1B, "escape": 0x1B,
                "backspace": 0x08, "tab": 0x09, "del": 0x2E, "delete": 0x2E, "ins": 0x2D, "insert": 0x2D,
                "home": 0x24, "end": 0x23, "pgup": 0x21, "pgdn": 0x22,
                "up": 0x26, "down": 0x28, "left": 0x25, "right": 0x27,
                "f1": 0x70, "f2": 0x71, "f3": 0x72, "f4": 0x73, "f5": 0x74, "f6": 0x75,
                "f7": 0x76, "f8": 0x77, "f9": 0x78, "f10": 0x79, "f11": 0x7A, "f12": 0x7B,
                "`": 0xC0
            }

            for p in parts:
                vk = vk_map.get(p)
                if not vk and len(p) == 1 and p.isalpha():
                    vk = ord(p.upper())
                elif not vk and len(p) == 1 and p.isdigit():
                    vk = ord(p)

                if vk:
                    user32.keybd_event(vk, 0, 0, 0)
                    keys_to_release.append(vk)
                    time.sleep(0.01)

            time.sleep(0.02)
            for vk in reversed(keys_to_release):
                user32.keybd_event(vk, 0, KEYEVENTF_KEYUP, 0)

        threading.Thread(target=worker, daemon=True).start()
        return True

    def _toggle_always_on_top(self, hwnd):
        ex_style = user32.GetWindowLongW(hwnd, -20)
        is_topmost = (ex_style & WS_EX_TOPMOST) != 0
        target = HWND_NOTOPMOST if is_topmost else HWND_TOPMOST
        user32.SetWindowPos(hwnd, target, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE)

        title_buf = ctypes.create_unicode_buffer(256)
        user32.GetWindowTextW(hwnd, title_buf, 256)
        win_title = title_buf.value or "Window"

        if is_topmost:
            self.osd.show_toast("Window Unpinned", f"Normal: {win_title[:30]}")
        else:
            self.osd.show_toast("Window Pinned on Top", f"Sticky: {win_title[:30]}")

    def _teleport_cursor_to_next_monitor(self, cur_pt):
        monitors = []
        def _mon_enum(hMon, hdc, lprc, lParam):
            r = lprc.contents
            monitors.append((r.left, r.top, r.right, r.bottom))
            return True

        user32.EnumDisplayMonitors(0, 0, MONITORENUMPROC(_mon_enum), 0)
        if len(monitors) <= 1:
            self.osd.show_toast("Single Monitor Active", "Teleport requires 2+ screens")
            return

        cur_idx = 0
        for i, (l, t, r, b) in enumerate(monitors):
            if l <= cur_pt.x < r and t <= cur_pt.y < b:
                cur_idx = i
                break

        next_idx = (cur_idx + 1) % len(monitors)
        nl, nt, nr, nb = monitors[next_idx]
        cx = (nl + nr) // 2
        cy = (nt + nb) // 2
        user32.SetCursorPos(cx, cy)
        self.osd.show_toast(f"Cursor Teleported", f"Active on Monitor {next_idx + 1}")

    def _toggle_mic_mute(self):
        user32.SendMessageW(0xFFFF, 0x0319, 0, 44 << 16)  # APPCOMMAND_MIC_ON_OFF_TOGGLE
        self.mic_is_muted = not self.mic_is_muted
        status = "MICROPHONE MUTED 🔴" if self.mic_is_muted else "MICROPHONE LIVE 🟢"
        self.osd.show_toast(status, "Universal Meeting Audio Toggle")

    def _hook_callback(self, nCode, wParam, lParam):
        if nCode < 0:
            return user32.CallNextHookEx(self._hook, nCode, wParam, lParam)

        struct = lParam.contents
        pt = struct.pt

        # Ignore injected events from our own smooth scroll or KVM
        if struct.flags & 1:
            return user32.CallNextHookEx(self._hook, nCode, wParam, lParam)

        # 0. Check Game Auto-Bypass
        cur_proc = self._get_active_process_name(pt)
        if self.cfg.get("general", {}).get("game_auto_bypass", True):
            blacklist = self.cfg.get("general", {}).get("game_blacklist", [])
            if cur_proc in [x.lower() for x in blacklist]:
                return user32.CallNextHookEx(self._hook, nCode, wParam, lParam)

        # Trigger live profile auto-adjust check if needed
        if wParam != WM_MOUSEMOVE:
            self._check_profile_transition(cur_proc, pt)

        modules = self.cfg.get("modules", {})
        active_prof = self._get_active_profile(cur_proc)
        prof_buttons = active_prof.get("buttons", {})

        # Forward remote KVM input if controlling external device
        if self.kvm.is_client_active:
            if wParam == WM_MOUSEMOVE:
                self.kvm.send_mouse_packet(f"MOVE {pt.x} {pt.y}")
            elif wParam == WM_LBUTTONDOWN:
                self.kvm.send_mouse_packet("LDOWN")
            elif wParam == WM_LBUTTONUP:
                self.kvm.send_mouse_packet("LUP")
            elif wParam == WM_RBUTTONDOWN:
                self.kvm.send_mouse_packet("RDOWN")
            elif wParam == WM_RBUTTONUP:
                self.kvm.send_mouse_packet("RUP")
            elif wParam == WM_MOUSEWHEEL:
                d = ctypes.c_short(struct.mouseData >> 16).value
                self.kvm.send_mouse_packet(f"WHEEL {d}")

        # ==========================================
        # 1. SHAKE-TO-FIND & SPOTLIGHT
        # ==========================================
        if wParam == WM_MOUSEMOVE:
            now = time.time()
            dx = pt.x - self.last_shake_pt[0]
            if abs(dx) > 35 and (now - self.last_shake_time) < 0.35:
                if (dx > 0 and self.last_shake_dx < 0) or (dx < 0 and self.last_shake_dx > 0):
                    self.shake_count += 1
                    if self.shake_count >= 3:
                        self.shake_count = 0
                        self.osd.show_shake_spotlight(pt.x, pt.y)
                self.last_shake_dx = dx
                self.last_shake_time = now
            elif (now - self.last_shake_time) > 0.4:
                self.shake_count = 0
            self.last_shake_pt = (pt.x, pt.y)

        # ==========================================
        # 2. ANYWHERE WINDOW RESIZE (ALT + RIGHT CLICK)
        # ==========================================
        if modules.get("anywhere_window_drag", {}).get("enabled", True):
            alt_pressed = (user32.GetAsyncKeyState(VK_MENU) & 0x8000) != 0
            if wParam == WM_RBUTTONDOWN and alt_pressed:
                hwnd = user32.WindowFromPoint(pt)
                root_hwnd = user32.GetAncestor(hwnd, 2)
                if root_hwnd:
                    self.is_alt_resizing = True
                    self.alt_resize_hwnd = root_hwnd
                    self.alt_resize_start_pt = (pt.x, pt.y)
                    rect = RECT()
                    user32.GetWindowRect(root_hwnd, ctypes.byref(rect))
                    self.alt_resize_win_rect = (rect.left, rect.top, rect.right - rect.left, rect.bottom - rect.top)
                    return 1

            elif wParam == WM_MOUSEMOVE and self.is_alt_resizing:
                dx = pt.x - self.alt_resize_start_pt[0]
                dy = pt.y - self.alt_resize_start_pt[1]
                ox, oy, ow, oh = self.alt_resize_win_rect
                nw = max(180, ow + dx)
                nh = max(120, oh + dy)
                user32.SetWindowPos(self.alt_resize_hwnd, 0, ox, oy, nw, nh, SWP_NOMOVE | SWP_NOZORDER)
                return 1

            elif wParam == WM_RBUTTONUP and self.is_alt_resizing:
                self.is_alt_resizing = False
                self.alt_resize_hwnd = None
                return 1

            # Anywhere Window Drag (Alt + Left Click)
            elif wParam == WM_LBUTTONDOWN and alt_pressed:
                hwnd = user32.WindowFromPoint(pt)
                root_hwnd = user32.GetAncestor(hwnd, 2)
                if root_hwnd:
                    self.is_alt_dragging = True
                    self.alt_drag_hwnd = root_hwnd
                    self.alt_drag_start_pt = (pt.x, pt.y)
                    rect = RECT()
                    user32.GetWindowRect(root_hwnd, ctypes.byref(rect))
                    self.alt_drag_win_pt = (rect.left, rect.top)
                    return 1

            elif wParam == WM_MOUSEMOVE and self.is_alt_dragging:
                dx = pt.x - self.alt_drag_start_pt[0]
                dy = pt.y - self.alt_drag_start_pt[1]
                user32.SetWindowPos(
                    self.alt_drag_hwnd, 0,
                    self.alt_drag_win_pt[0] + dx,
                    self.alt_drag_win_pt[1] + dy,
                    0, 0, SWP_NOSIZE
                )
                return 1

            elif wParam == WM_LBUTTONUP and self.is_alt_dragging:
                self.is_alt_dragging = False
                self.alt_drag_hwnd = None
                return 1

        # ==========================================
        # 3. 360° CANVAS PAN (BUTTON 4 + DRAG)
        # ==========================================
        if modules.get("canvas_pan_360", {}).get("enabled", False):
            if wParam == WM_MOUSEMOVE and self.xbutton1_down_time > 0:
                dx = pt.x - self.pan_start_pt[0]
                dy = pt.y - self.pan_start_pt[1]
                if abs(dx) > 3 or abs(dy) > 3:
                    self.is_canvas_panning = True
                    if abs(dx) > 2:
                        user32.mouse_event(MOUSEEVENTF_HWHEEL, 0, 0, int(-dx * 6), 0)
                    if abs(dy) > 2:
                        user32.mouse_event(MOUSEEVENTF_WHEEL, 0, 0, int(dy * 6), 0)
                    self.pan_start_pt = (pt.x, pt.y)
                    return 1

        # ==========================================
        # 4. TASKBAR HOVER VOLUME
        # ==========================================
        if wParam == WM_MOUSEWHEEL and modules.get("taskbar_scroll_volume", {}).get("enabled", False):
            hwnd_under_cursor = user32.WindowFromPoint(pt)
            class_buf = ctypes.create_unicode_buffer(64)
            user32.GetClassNameW(hwnd_under_cursor, class_buf, 64)
            c_name = class_buf.value

            if c_name in ("Shell_TrayWnd", "Shell_SecondaryTrayWnd", "TrayNotifyWnd"):
                delta = ctypes.c_short(struct.mouseData >> 16).value
                vk = VK_VOLUME_UP if delta > 0 else VK_VOLUME_DOWN
                step = modules.get("taskbar_scroll_volume", {}).get("volume_step", 2)
                for _ in range(step):
                    user32.keybd_event(vk, 0, 0, 0)
                    user32.keybd_event(vk, 0, KEYEVENTF_KEYUP, 0)
                return 1

        # ==========================================
        # 5. MIDDLE BUTTON: DEVICE SWITCHER, MIC MUTE, MULTI-MONITOR & PIN ON TOP
        # ==========================================
        shift_down = (user32.GetAsyncKeyState(VK_SHIFT) & 0x8000) != 0
        ctrl_down = (user32.GetAsyncKeyState(VK_CONTROL) & 0x8000) != 0

        # Shortcut: Shift + Middle Click -> Universal Mic Mute
        if wParam == WM_MBUTTONDOWN and shift_down and modules.get("universal_mic_mute", {}).get("enabled", False):
            self._toggle_mic_mute()
            return 1

        # Shortcut: Ctrl + Middle Click -> Multi-Monitor Cursor Teleport
        if wParam == WM_MBUTTONDOWN and ctrl_down and modules.get("multi_monitor_teleport", {}).get("enabled", False):
            self._teleport_cursor_to_next_monitor(pt)
            return 1

        dev_cfg = modules.get("device_switcher", {})
        dev_enabled = dev_cfg.get("enabled", False)
        pin_enabled = modules.get("middle_click_pin_ontop", {}).get("enabled", False)
        m_action = prof_buttons.get("Middle Button", "")
        has_m_action = m_action and not m_action.startswith("** No Change")

        if wParam == WM_MBUTTONDOWN:
            self.mbutton_down_time = time.time()
            self.mbutton_is_held = False

            if dev_enabled:
                threshold = dev_cfg.get("hold_threshold_ms", 260) / 1000.0
                self.current_device_selection = dev_cfg.get("active_device_index", 0)

                def trigger_hold_menu():
                    if self.mbutton_down_time > 0 and (time.time() - self.mbutton_down_time >= threshold):
                        self.mbutton_is_held = True
                        devices = dev_cfg.get("devices", [])
                        self.osd.show_device_switcher(devices, self.current_device_selection)

                self.mbutton_hold_timer = threading.Timer(threshold, trigger_hold_menu)
                self.mbutton_hold_timer.start()

            # If middle button has a custom action, or device switcher or titlebar pin is enabled,
            # intercept down so raw middle click doesn't trigger unwanted host behaviors
            if has_m_action or dev_enabled or pin_enabled:
                return 1
            return user32.CallNextHookEx(self._hook, nCode, wParam, lParam)

        elif wParam == WM_MOUSEWHEEL and self.mbutton_is_held and dev_enabled:
            devices = dev_cfg.get("devices", [])
            delta = ctypes.c_short(struct.mouseData >> 16).value
            if delta > 0:
                self.current_device_selection = (self.current_device_selection - 1) % len(devices)
            else:
                self.current_device_selection = (self.current_device_selection + 1) % len(devices)
            self.osd.show_device_switcher(devices, self.current_device_selection)
            return 1

        elif wParam == WM_MBUTTONUP:
            if self.mbutton_hold_timer:
                self.mbutton_hold_timer.cancel()
                self.mbutton_hold_timer = None

            duration = time.time() - self.mbutton_down_time if self.mbutton_down_time > 0 else 0
            self.mbutton_down_time = 0

            if self.mbutton_is_held:
                self.mbutton_is_held = False
                self.osd.hide_device_switcher()
                dev_cfg["active_device_index"] = self.current_device_selection
                devices = dev_cfg.get("devices", [])
                if self.current_device_selection < len(devices):
                    target = devices[self.current_device_selection]
                    if target.get("is_local", False):
                        self.kvm.disconnect_remote()
                        self.osd.show_toast(f"Active Device: {target.get('name')}", "Controlling Local PC")
                    else:
                        remote_ip = target.get("ip")
                        self.osd.show_toast(f"Connecting to {target.get('name')}...", f"IP: {remote_ip}")
                        self.kvm.connect_to_remote(
                            remote_ip,
                            on_success=lambda ip: self.osd.show_toast(f"Connected to {target.get('name')}", "Remote KVM Active"),
                            on_fail=lambda ip, err: self.osd.show_toast("Remote Connection Failed", "Falling back to Local PC")
                        )
                return 1

            # Check Title Bar Pin
            if pin_enabled and duration < 0.35:
                hwnd = user32.WindowFromPoint(pt)
                root_hwnd = user32.GetAncestor(hwnd, 2)
                if root_hwnd:
                    hit = user32.SendMessageW(root_hwnd, 0x0084, 0, (pt.y << 16) | (pt.x & 0xFFFF))
                    if hit == 2:  # HTCAPTION
                        self._toggle_always_on_top(root_hwnd)
                        return 1

            if has_m_action:
                self._execute_action(m_action)
                return 1

            # Passthrough middle click: if down was intercepted for hold gestures, replay clean click!
            if dev_enabled or pin_enabled:
                user32.mouse_event(MOUSEEVENTF_MIDDLEDOWN, 0, 0, 0, 0)
                user32.mouse_event(MOUSEEVENTF_MIDDLEUP, 0, 0, 0, 0)
                return 1

            return user32.CallNextHookEx(self._hook, nCode, wParam, lParam)

        # ==========================================
        # 6. KINETIC SMOOTH SCROLL (PHYSICS MOMENTUM) & WHEEL REMAP
        # ==========================================
        if wParam == WM_MOUSEWHEEL and not self.mbutton_is_held:
            delta = ctypes.c_short(struct.mouseData >> 16).value
            w_action = prof_buttons.get("Wheel Up" if delta > 0 else "Wheel Down", "")
            if w_action and not w_action.startswith("** No Change"):
                self._execute_action(w_action)
                return 1

            sc_cfg = modules.get("smooth_scroll", {})
            if sc_cfg.get("enabled", False):
                raw_delta = delta
                if sc_cfg.get("reverse_direction", False):
                    raw_delta = -raw_delta
                free_spin = sc_cfg.get("free_spin_simulation", True)
                self.kinetic_scroll.add_delta(raw_delta, free_spin=free_spin)
                return 1  # Intercept jerky hardware notch!

        # ==========================================
        # 7. SMART BUTTON REMAP (BUTTON 4 & 5) + AI RING
        # ==========================================
        remap_cfg = modules.get("smart_remap", {})
        if remap_cfg.get("enabled", True):
            btn_id = struct.mouseData >> 16
            thresh = remap_cfg.get("hold_threshold_ms", 250) / 1000.0

            if wParam == WM_XBUTTONDOWN:
                if btn_id == XBUTTON1:
                    self.xbutton1_down_time = time.time()
                    self.pan_start_pt = (pt.x, pt.y)
                    self.is_canvas_panning = False
                    return 1
                elif btn_id == XBUTTON2:
                    self.xbutton2_down_time = time.time()
                    return 1

            elif wParam == WM_XBUTTONUP:
                if btn_id == XBUTTON1:
                    dur = time.time() - self.xbutton1_down_time if self.xbutton1_down_time > 0 else 0
                    self.xbutton1_down_time = 0

                    if self.is_canvas_panning:
                        self.is_canvas_panning = False
                        return 1

                    if dur >= thresh:
                        action = prof_buttons.get("Button 4 (Long Press)", "")
                        if not action or action.startswith("** No Change"):
                            action = prof_buttons.get("Button 4 (Side Down)", "")
                    else:
                        action = prof_buttons.get("Button 4 (Side Down)", "")

                    if action and not action.startswith("** No Change"):
                        self._execute_action(action)
                        return 1
                    else:
                        # Passthrough: Replay native XBUTTON1 down + up so Back works 100% in all apps
                        user32.mouse_event(MOUSEEVENTF_XDOWN, 0, 0, XBUTTON1, 0)
                        user32.mouse_event(MOUSEEVENTF_XUP, 0, 0, XBUTTON1, 0)
                        return 1

                elif btn_id == XBUTTON2:
                    dur = time.time() - self.xbutton2_down_time if self.xbutton2_down_time > 0 else 0
                    self.xbutton2_down_time = 0
                    now = time.time()

                    # Check Double-Click for Logi AI Action Ring
                    if modules.get("ai_action_ring", {}).get("enabled", False) and (now - self.last_button5_up_time < 0.32):
                        self.last_button5_up_time = 0
                        self.osd.show_ai_ring(pt.x, pt.y, self._handle_ai_ring_action)
                        return 1

                    self.last_button5_up_time = now

                    if dur >= thresh:
                        action = prof_buttons.get("Button 5 (Long Press)", "")
                        if not action or action.startswith("** No Change"):
                            action = prof_buttons.get("Button 5 (Side Up)", "")
                    else:
                        action = prof_buttons.get("Button 5 (Side Up)", "")

                    if action and not action.startswith("** No Change"):
                        self._execute_action(action)
                        return 1
                    else:
                        # Passthrough: Replay native XBUTTON2 down + up so Forward works 100% in all apps
                        user32.mouse_event(MOUSEEVENTF_XDOWN, 0, 0, XBUTTON2, 0)
                        user32.mouse_event(MOUSEEVENTF_XUP, 0, 0, XBUTTON2, 0)
                        return 1

        return user32.CallNextHookEx(self._hook, nCode, wParam, lParam)

    def _handle_ai_ring_action(self, action_name: str):
        self._execute_action("Copy (Ctrl+C)")
        time.sleep(0.08)
        self.osd.show_toast(f"AI: {action_name}", "Selection copied to clipboard")

    def _run_hook_loop(self):
        self._callback_inst = HOOKPROC(self._hook_callback)
        self._hook = user32.SetWindowsHookExW(WH_MOUSE_LL, self._callback_inst, 0, 0)
        if not self._hook:
            print("Failed to install WH_MOUSE_LL hook.")
            return

        msg = wintypes.MSG()
        while self._running:
            res = user32.GetMessageW(ctypes.byref(msg), 0, 0, 0)
            if res <= 0:
                break
            user32.TranslateMessage(ctypes.byref(msg))
            user32.DispatchMessageW(ctypes.byref(msg))

        if self._hook:
            user32.UnhookWindowsHookEx(self._hook)
            self._hook = None
