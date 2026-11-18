"""
OmniMouse - Clean On-Screen Display (OSD) Engine
Provides sleek, lightweight overlays for:
- 3-Device Switching Capsule
- Logi AI Action Ring Palette
- Presentation / Shake-to-Find Spotlight Ring
- Status Toasts with functional visual signals.
Crafted without AI-slop: crisp geometry, precise contrast, instant feedback.
"""

import tkinter as tk
import threading
import time

class OSDManager:
    def __init__(self):
        self.root = None
        self.toast_window = None
        self.device_window = None
        self.ai_window = None
        self.spotlight_window = None
        self.is_ready = False
        self._thread = threading.Thread(target=self._run_tk_loop, daemon=True)
        self._thread.start()
        while not self.is_ready:
            time.sleep(0.02)

    def _run_tk_loop(self):
        self.root = tk.Tk()
        self.root.withdraw()
        self.is_ready = True
        self.root.mainloop()

    # ==========================================
    # 1. STATUS TOAST NOTIFICATION
    # ==========================================
    def show_toast(self, title: str, subtitle: str = "", duration_ms: int = 1500):
        if not self.is_ready:
            return
        self.root.after(0, self._render_toast, title, subtitle, duration_ms)

    def _render_toast(self, title: str, subtitle: str, duration_ms: int):
        if self.toast_window and self.toast_window.winfo_exists():
            self.toast_window.destroy()

        tw = tk.Toplevel(self.root)
        self.toast_window = tw
        tw.overrideredirect(True)
        tw.attributes("-topmost", True)
        tw.attributes("-alpha", 0.94)

        BG_COLOR = "#12141A"
        BORDER_COLOR = "#2B303C"
        TEXT_PRIMARY = "#FFFFFF"
        TEXT_SECONDARY = "#8E97A8"
        ACCENT_COLOR = "#2563EB"

        container = tk.Frame(tw, bg=BG_COLOR, highlightbackground=BORDER_COLOR, highlightthickness=1, padx=16, pady=10)
        container.pack()

        indicator = tk.Frame(container, bg=ACCENT_COLOR, width=4, height=24)
        indicator.pack(side=tk.LEFT, fill=tk.Y, padx=(0, 12))

        text_frame = tk.Frame(container, bg=BG_COLOR)
        text_frame.pack(side=tk.LEFT, fill=tk.BOTH, expand=True)

        lbl_title = tk.Label(text_frame, text=title, font=("Segoe UI", 10, "bold"), fg=TEXT_PRIMARY, bg=BG_COLOR, anchor="w")
        lbl_title.pack(anchor="w")

        if subtitle:
            lbl_sub = tk.Label(text_frame, text=subtitle, font=("Segoe UI", 8), fg=TEXT_SECONDARY, bg=BG_COLOR, anchor="w")
            lbl_sub.pack(anchor="w")

        tw.update_idletasks()
        w = tw.winfo_width()
        h = tw.winfo_height()
        sw = tw.winfo_screenwidth()
        sh = tw.winfo_screenheight()

        x = (sw - w) // 2
        y = sh - h - 72
        tw.geometry(f"+{x}+{y}")
        tw.after(duration_ms, tw.destroy)

    # ==========================================
    # 2. 3-DEVICE CAPSULE SWITCHER
    # ==========================================
    def show_device_switcher(self, devices: list, active_index: int):
        if not self.is_ready:
            return
        self.root.after(0, self._render_device_switcher, devices, active_index)

    def hide_device_switcher(self):
        if not self.is_ready:
            return
        self.root.after(0, self._close_device_switcher)

    def _render_device_switcher(self, devices: list, active_index: int):
        if self.device_window and self.device_window.winfo_exists():
            self.device_window.destroy()

        dw = tk.Toplevel(self.root)
        self.device_window = dw
        dw.overrideredirect(True)
        dw.attributes("-topmost", True)
        dw.attributes("-alpha", 0.96)

        BG_BASE = "#0F1117"
        BORDER_BASE = "#282E3B"
        CARD_INACTIVE = "#171A23"
        CARD_ACTIVE = "#2563EB"
        TEXT_PRI = "#FFFFFF"
        TEXT_MUTED = "#828C9F"

        main_box = tk.Frame(dw, bg=BG_BASE, highlightbackground=BORDER_BASE, highlightthickness=1, padx=20, pady=16)
        main_box.pack()

        header_lbl = tk.Label(main_box, text="3-DEVICE SCREEN SWITCHER", font=("Segoe UI", 8, "bold"), fg=TEXT_MUTED, bg=BG_BASE)
        header_lbl.pack(anchor="center", pady=(0, 10))

        capsule_row = tk.Frame(main_box, bg=BG_BASE)
        capsule_row.pack()

        for i, dev in enumerate(devices):
            is_cur = (i == active_index)
            c_bg = CARD_ACTIVE if is_cur else CARD_INACTIVE
            t_col = TEXT_PRI if is_cur else TEXT_MUTED

            btn_frame = tk.Frame(capsule_row, bg=c_bg, highlightbackground="#363E4F" if not is_cur else "#60A5FA", highlightthickness=1, padx=14, pady=8)
            btn_frame.pack(side=tk.LEFT, padx=6)

            idx_lbl = tk.Label(btn_frame, text=f"[{dev.get('id', i+1)}]", font=("Segoe UI", 9, "bold"), fg=t_col, bg=c_bg)
            idx_lbl.pack(side=tk.LEFT, padx=(0, 6))

            name_lbl = tk.Label(btn_frame, text=dev.get("name", f"Device {i+1}"), font=("Segoe UI", 10, "bold" if is_cur else "normal"), fg=TEXT_PRI, bg=c_bg)
            name_lbl.pack(side=tk.LEFT)

            if is_cur:
                status_lbl = tk.Label(btn_frame, text=" ACTIVE", font=("Segoe UI", 8, "bold"), fg="#93C5FD", bg=c_bg)
                status_lbl.pack(side=tk.LEFT, padx=(4, 0))

        dw.update_idletasks()
        w = dw.winfo_width()
        h = dw.winfo_height()
        sw = dw.winfo_screenwidth()
        sh = dw.winfo_screenheight()

        x = (sw - w) // 2
        y = (sh - h) // 2
        dw.geometry(f"+{x}+{y}")

    def _close_device_switcher(self):
        if self.device_window and self.device_window.winfo_exists():
            self.device_window.destroy()
            self.device_window = None

    # ==========================================
    # 3. LOGI AI ACTION RING PALETTE
    # ==========================================
    def show_ai_ring(self, x: int, y: int, on_action_callback=None):
        if not self.is_ready:
            return
        self.root.after(0, self._render_ai_ring, x, y, on_action_callback)

    def _render_ai_ring(self, x: int, y: int, callback):
        if self.ai_window and self.ai_window.winfo_exists():
            self.ai_window.destroy()

        aw = tk.Toplevel(self.root)
        self.ai_window = aw
        aw.overrideredirect(True)
        aw.attributes("-topmost", True)
        aw.attributes("-alpha", 0.96)

        BG = "#131620"
        BORDER = "#2B3242"
        BOX_BG = "#1A1E2C"
        TEXT_PRI = "#FFFFFF"

        container = tk.Frame(aw, bg=BG, highlightbackground=BORDER, highlightthickness=1, padx=8, pady=8)
        container.pack()

        lbl = tk.Label(container, text="LOGI AI PROMPT RING", font=("Segoe UI", 7, "bold"), fg="#8A94A4", bg=BG)
        lbl.pack(anchor="w", padx=6, pady=(0, 4))

        actions = [
            ("📝 Summarize Text", "Ringkas poin-poin utama"),
            ("✍️ Polish & Rephrase", "Perbaiki kalimat & nada"),
            ("🌐 Instant Translate", "Terjemahkan bahasa"),
            ("💻 Explain Code Logic", "Jelaskan alur fungsi")
        ]

        def make_cmd(act_name):
            def handler():
                aw.destroy()
                if callback:
                    callback(act_name)
            return handler

        for act_title, act_sub in actions:
            btn = tk.Button(
                container, text=f"{act_title}\n  {act_sub}", font=("Segoe UI", 8),
                bg=BOX_BG, fg=TEXT_PRI, activebackground="#2563EB", activeforeground="#FFFFFF",
                bd=0, padx=12, pady=6, relief=tk.FLAT, anchor="w", justify="left", cursor="hand2",
                command=make_cmd(act_title)
            )
            btn.pack(fill=tk.X, pady=2)

        # Close on focus loss or click outside
        aw.bind("<FocusOut>", lambda e: aw.destroy())

        aw.update_idletasks()
        w = aw.winfo_width()
        h = aw.winfo_height()
        aw.geometry(f"+{x+10}+{y+10}")
        aw.focus_force()

    # ==========================================
    # 4. SHAKE-TO-FIND SPOTLIGHT
    # ==========================================
    def show_shake_spotlight(self, x: int, y: int):
        if not self.is_ready:
            return
        self.root.after(0, self._render_shake_spotlight, x, y)

    def _render_shake_spotlight(self, x: int, y: int):
        if self.spotlight_window and self.spotlight_window.winfo_exists():
            return  # Already visible

        sw = tk.Toplevel(self.root)
        self.spotlight_window = sw
        sw.overrideredirect(True)
        sw.attributes("-topmost", True)
        sw.attributes("-alpha", 0.75)

        size = 120
        canvas = tk.Canvas(sw, width=size, height=size, bg="#000000", highlightthickness=0)
        sw.attributes("-transparentcolor", "#000000")
        canvas.pack()

        # Crisp concentric target rings
        canvas.create_oval(10, 10, size-10, size-10, outline="#2563EB", width=3)
        canvas.create_oval(30, 30, size-30, size-30, outline="#60A5FA", width=2)
        canvas.create_oval(54, 54, size-54, size-54, fill="#FFFFFF", outline="")

        sw.geometry(f"+{x - size//2}+{y - size//2}")
        sw.after(850, sw.destroy)
