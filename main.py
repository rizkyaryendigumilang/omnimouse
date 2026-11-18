"""
OmniMouse - All-in-One Native Mouse Engine
Entry point linking Hook, OSD, Tray, and Modern GUI.
"""

import sys
import os
import tkinter as tk
import config
from osd import OSDManager
from hook import MouseHookEngine
from gui import OmniMouseApp
from tray import TrayController

def main():
    # 1. Load persistent configuration
    cfg = config.load_config()

    def handle_save_config(updated_cfg):
        config.save_config(updated_cfg)

    # 2. Start OSD Manager
    osd = OSDManager()

    # 3. Start Low-Level Mouse Hook
    hook_engine = MouseHookEngine(cfg, osd)
    hook_engine.start()

    # 4. Initialize GUI
    root = tk.Tk()
    app = OmniMouseApp(root, cfg, handle_save_config)

    # 5. Initialize System Tray
    def on_show_gui():
        root.after(0, app.show_window)

    def on_quit():
        hook_engine.stop()
        root.after(0, root.destroy)
        sys.exit(0)

    tray = TrayController(on_show_gui, on_quit)
    tray.start()

    # Initial boot notification
    osd.show_toast("OmniMouse Active", "Session 1 Hook running | Close to hide to tray")

    # Run Tkinter mainloop
    root.mainloop()

if __name__ == "__main__":
    try:
        main()
    except Exception as e:
        import traceback
        base_dir = os.path.dirname(sys.executable if getattr(sys, 'frozen', False) else os.path.abspath(__file__))
        with open(os.path.join(base_dir, "crash.log"), "w", encoding="utf-8") as f:
            f.write(traceback.format_exc())
