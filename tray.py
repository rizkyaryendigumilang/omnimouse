"""
OmniMouse - System Tray Integration
Keeps the application running silently near the Windows clock (<6 MB RAM).
Double-clicking or selecting menu restores the main dashboard.
"""

import threading
from PIL import Image, ImageDraw
import pystray

def create_tray_icon_image():
    """Generates a crisp 32x32 minimalist mouse glyph."""
    image = Image.new("RGBA", (32, 32), (0, 0, 0, 0))
    draw = ImageDraw.Draw(image)

    # Mouse body outline
    draw.rounded_rectangle([7, 4, 25, 27], radius=8, outline="#FFFFFF", width=2)
    # Scroll wheel accent
    draw.line([16, 8, 16, 14], fill="#2563EB", width=2)

    return image

class TrayController:
    def __init__(self, on_show_gui, on_quit):
        self.on_show_gui = on_show_gui
        self.on_quit = on_quit
        self.icon = None
        self._thread = None

    def start(self):
        def _run():
            img = create_tray_icon_image()
            menu = pystray.Menu(
                pystray.MenuItem("Buka OmniMouse Studio", self._show_action, default=True),
                pystray.MenuItem("Keluar (Quit)", self._quit_action)
            )
            self.icon = pystray.Icon("OmniMouse", img, "OmniMouse - All-in-One Utility", menu)
            self.icon.run()

        self._thread = threading.Thread(target=_run, daemon=True)
        self._thread.start()

    def _show_action(self, icon, item):
        self.on_show_gui()

    def _quit_action(self, icon, item):
        if self.icon:
            self.icon.stop()
        self.on_quit()

    def stop(self):
        if self.icon:
            self.icon.stop()
