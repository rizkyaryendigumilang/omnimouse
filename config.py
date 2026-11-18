"""
OmniMouse - Configuration Manager (Profile-Based Architecture ala XMBC)
Supports unlimited per-application profiles, full button remapping dropdowns, and master toggles.
"""

import json
import os
import sys

ACTION_PRESETS = [
    "** No Change (Passthrough) **",
    "Back (Alt+Left)",
    "Forward (Alt+Right)",
    "Undo (Ctrl+Z)",
    "Redo (Ctrl+Y)",
    "Copy (Ctrl+C)",
    "Paste (Ctrl+V)",
    "Cut (Ctrl+X)",
    "Save (Ctrl+S)",
    "Select All (Ctrl+A)",
    "Close Tab / Window (Ctrl+W)",
    "Reopen Closed Tab (Ctrl+Shift+T)",
    "New Tab (Ctrl+T)",
    "Refresh / Reload (F5)",
    "Clipboard History (Win+V)",
    "Snipping Tool / Screenshot (Win+Shift+S)",
    "Windows Search (Win+S)",
    "PowerToys Run (Alt+Space)",
    "Show Desktop (Win+D)",
    "Task View (Win+Tab)",
    "Lock Workstation (Win+L)",
    "Format Document / Code (Shift+Alt+F)",
    "Go to Definition (F12)",
    "Toggle Terminal (Ctrl+`)",
    "Volume Up",
    "Volume Down",
    "Mute Audio",
    "Media: Play / Pause",
    "Media: Next Track",
    "Media: Prev Track",
    "Custom Keystroke..."
]

BUTTON_KEYS = [
    "Left Button",
    "Right Button",
    "Middle Button",
    "Button 4 (Side Down)",
    "Button 5 (Side Up)",
    "Button 4 (Long Press)",
    "Button 5 (Long Press)",
    "Wheel Up",
    "Wheel Down"
]

DEFAULT_PROFILES = [   {   'buttons': {   'Button 4 (Long Press)': 'Clipboard History (Win+V)',
                       'Button 4 (Side Down)': '** No Change (Passthrough) **',
                       'Button 5 (Long Press)': 'Snipping Tool / Screenshot (Win+Shift+S)',
                       'Button 5 (Side Up)': '** No Change (Passthrough) **',
                       'Left Button': '** No Change (Passthrough) **',
                       'Middle Button': '** No Change (Passthrough) **',
                       'Right Button': '** No Change (Passthrough) **',
                       'Wheel Down': '** No Change (Passthrough) **',
                       'Wheel Up': '** No Change (Passthrough) **'},
        'description': 'Pengaturan universal untuk semua aplikasi',
        'name': 'Default (Global)',
        'process': '*'},
    {   'buttons': {   'Button 4 (Long Press)': '** No Change (Passthrough) **',
                       'Button 4 (Side Down)': 'Undo (CTRL+z)',
                       'Button 5 (Long Press)': '** No Change (Passthrough) **',
                       'Button 5 (Side Up)': 'Format Document (SHIFT+ALT+f)',
                       'Left Button': '** No Change (Passthrough) **',
                       'Middle Button': 'Go to Definition (F12)',
                       'Right Button': '** No Change (Passthrough) **',
                       'Wheel Down': '** No Change (Passthrough) **',
                       'Wheel Up': '** No Change (Passthrough) **'},
        'description': 'Coding & Web Dev',
        'name': 'Coding & Web Dev (Visual Studio Code)',
        'process': 'Code.exe'},
    {   'buttons': {   'Button 4 (Long Press)': '** No Change (Passthrough) **',
                       'Button 4 (Side Down)': 'Reopen Closed Tab (CTRL+SHIFT+t)',
                       'Button 5 (Long Press)': '** No Change (Passthrough) **',
                       'Button 5 (Side Up)': 'Close Tab (CTRL+w)',
                       'Left Button': '** No Change (Passthrough) **',
                       'Middle Button': '** No Change (Passthrough) **',
                       'Right Button': '** No Change (Passthrough) **',
                       'Wheel Down': '** No Change (Passthrough) **',
                       'Wheel Up': '** No Change (Passthrough) **'},
        'description': 'Web Browser & Research',
        'name': 'Web Browser & Research (Google Chrome)',
        'process': 'chrome.exe'},
    {   'buttons': {   'Button 4 (Long Press)': '** No Change (Passthrough) **',
                       'Button 4 (Side Down)': 'New Tab (CTRL+t)',
                       'Button 5 (Long Press)': '** No Change (Passthrough) **',
                       'Button 5 (Side Up)': 'Close Tab (CTRL+w)',
                       'Left Button': '** No Change (Passthrough) **',
                       'Middle Button': '** No Change (Passthrough) **',
                       'Right Button': '** No Change (Passthrough) **',
                       'Wheel Down': '** No Change (Passthrough) **',
                       'Wheel Up': '** No Change (Passthrough) **'},
        'description': 'Web Browser',
        'name': 'Web Browser (Microsoft Edge)',
        'process': 'msedge.exe'},
    {   'buttons': {   'Button 4 (Long Press)': '** No Change (Passthrough) **',
                       'Button 4 (Side Down)': 'Send Request (CTRL+ENTER)',
                       'Button 5 (Long Press)': '** No Change (Passthrough) **',
                       'Button 5 (Side Up)': 'New Request Tab (CTRL+t)',
                       'Left Button': '** No Change (Passthrough) **',
                       'Middle Button': '** No Change (Passthrough) **',
                       'Right Button': '** No Change (Passthrough) **',
                       'Wheel Down': '** No Change (Passthrough) **',
                       'Wheel Up': '** No Change (Passthrough) **'},
        'description': 'API Testing',
        'name': 'API Testing (Postman)',
        'process': 'Postman.exe'},
    {   'buttons': {   'Button 4 (Long Press)': '** No Change (Passthrough) **',
                       'Button 4 (Side Down)': 'Paste (CTRL+v)',
                       'Button 5 (Long Press)': '** No Change (Passthrough) **',
                       'Button 5 (Side Up)': 'Cancel (CTRL+c)',
                       'Left Button': '** No Change (Passthrough) **',
                       'Middle Button': 'Enter',
                       'Right Button': '** No Change (Passthrough) **',
                       'Wheel Down': '** No Change (Passthrough) **',
                       'Wheel Up': '** No Change (Passthrough) **'},
        'description': 'PowerShell Console',
        'name': 'PowerShell Console (PowerShell)',
        'process': 'powershell.exe'},
    {   'buttons': {   'Button 4 (Long Press)': '** No Change (Passthrough) **',
                       'Button 4 (Side Down)': 'Paste (CTRL+v)',
                       'Button 5 (Long Press)': '** No Change (Passthrough) **',
                       'Button 5 (Side Up)': 'Cancel (CTRL+c)',
                       'Left Button': '** No Change (Passthrough) **',
                       'Middle Button': 'Enter',
                       'Right Button': '** No Change (Passthrough) **',
                       'Wheel Down': '** No Change (Passthrough) **',
                       'Wheel Up': '** No Change (Passthrough) **'},
        'description': 'Windows Terminal',
        'name': 'Windows Terminal (Windows Terminal)',
        'process': 'WindowsTerminal.exe'},
    {   'buttons': {   'Button 4 (Long Press)': '** No Change (Passthrough) **',
                       'Button 4 (Side Down)': 'Paste Unix (SHIFT+INS)',
                       'Button 5 (Long Press)': '** No Change (Passthrough) **',
                       'Button 5 (Side Up)': 'Previous Command (UP)',
                       'Left Button': '** No Change (Passthrough) **',
                       'Middle Button': '** No Change (Passthrough) **',
                       'Right Button': '** No Change (Passthrough) **',
                       'Wheel Down': '** No Change (Passthrough) **',
                       'Wheel Up': '** No Change (Passthrough) **'},
        'description': 'Git Bash Shell',
        'name': 'Git Bash Shell (Git Bash)',
        'process': 'mintty.exe'},
    {   'buttons': {   'Button 4 (Long Press)': '** No Change (Passthrough) **',
                       'Button 4 (Side Down)': 'Paste Unix (SHIFT+INS)',
                       'Button 5 (Long Press)': '** No Change (Passthrough) **',
                       'Button 5 (Side Up)': 'Previous Command (UP)',
                       'Left Button': '** No Change (Passthrough) **',
                       'Middle Button': '** No Change (Passthrough) **',
                       'Right Button': '** No Change (Passthrough) **',
                       'Wheel Down': '** No Change (Passthrough) **',
                       'Wheel Up': '** No Change (Passthrough) **'},
        'description': 'WSL Ubuntu Shell',
        'name': 'WSL Ubuntu Shell (WSL Bash)',
        'process': 'bash.exe'},
    {   'buttons': {   'Button 4 (Long Press)': '** No Change (Passthrough) **',
                       'Button 4 (Side Down)': 'Undo (CTRL+z)',
                       'Button 5 (Long Press)': '** No Change (Passthrough) **',
                       'Button 5 (Side Up)': 'Repeat Action (F4)',
                       'Left Button': '** No Change (Passthrough) **',
                       'Middle Button': '** No Change (Passthrough) **',
                       'Right Button': '** No Change (Passthrough) **',
                       'Wheel Down': '** No Change (Passthrough) **',
                       'Wheel Up': '** No Change (Passthrough) **'},
        'description': 'Spreadsheet & Data',
        'name': 'Spreadsheet & Data (Microsoft Excel)',
        'process': 'EXCEL.EXE'},
    {   'buttons': {   'Button 4 (Long Press)': '** No Change (Passthrough) **',
                       'Button 4 (Side Down)': 'Copy (CTRL+c)',
                       'Button 5 (Long Press)': '** No Change (Passthrough) **',
                       'Button 5 (Side Up)': 'Paste (CTRL+v)',
                       'Left Button': '** No Change (Passthrough) **',
                       'Middle Button': '** No Change (Passthrough) **',
                       'Right Button': '** No Change (Passthrough) **',
                       'Wheel Down': '** No Change (Passthrough) **',
                       'Wheel Up': '** No Change (Passthrough) **'},
        'description': 'Document Drafting',
        'name': 'Document Drafting (Microsoft Word)',
        'process': 'WINWORD.EXE'},
    {   'buttons': {   'Button 4 (Long Press)': '** No Change (Passthrough) **',
                       'Button 4 (Side Down)': 'Previous Slide (PGUP)',
                       'Button 5 (Long Press)': '** No Change (Passthrough) **',
                       'Button 5 (Side Up)': 'Start Slideshow (F5)',
                       'Left Button': '** No Change (Passthrough) **',
                       'Middle Button': 'Black Screen Toggle (b)',
                       'Right Button': '** No Change (Passthrough) **',
                       'Wheel Down': '** No Change (Passthrough) **',
                       'Wheel Up': '** No Change (Passthrough) **'},
        'description': 'Presentation Slideshow',
        'name': 'Presentation Slideshow (Microsoft PowerPoint)',
        'process': 'POWERPNT.EXE'},
    {   'buttons': {   'Button 4 (Long Press)': '** No Change (Passthrough) **',
                       'Button 4 (Side Down)': 'Undo (CTRL+z)',
                       'Button 5 (Long Press)': '** No Change (Passthrough) **',
                       'Button 5 (Side Up)': 'New Page (CTRL+n)',
                       'Left Button': '** No Change (Passthrough) **',
                       'Middle Button': 'Screen Clip (WIN+SHIFT+s)',
                       'Right Button': '** No Change (Passthrough) **',
                       'Wheel Down': '** No Change (Passthrough) **',
                       'Wheel Up': '** No Change (Passthrough) **'},
        'description': 'Digital Notes',
        'name': 'Digital Notes (Microsoft OneNote)',
        'process': 'ONENOTE.EXE'},
    {   'buttons': {   'Button 4 (Long Press)': '** No Change (Passthrough) **',
                       'Button 4 (Side Down)': 'Reply (CTRL+r)',
                       'Button 5 (Long Press)': '** No Change (Passthrough) **',
                       'Button 5 (Side Up)': 'Mark as Read (CTRL+q)',
                       'Left Button': '** No Change (Passthrough) **',
                       'Middle Button': 'Delete Mail (DEL)',
                       'Right Button': '** No Change (Passthrough) **',
                       'Wheel Down': '** No Change (Passthrough) **',
                       'Wheel Up': '** No Change (Passthrough) **'},
        'description': 'Mail Client',
        'name': 'Mail Client (Microsoft Outlook)',
        'process': 'OUTLOOK.EXE'},
    {   'buttons': {   'Button 4 (Long Press)': '** No Change (Passthrough) **',
                       'Button 4 (Side Down)': 'Refresh Realtime Orderbook (F5)',
                       'Button 5 (Long Press)': '** No Change (Passthrough) **',
                       'Button 5 (Side Up)': 'Fullscreen Chart (F11)',
                       'Left Button': '** No Change (Passthrough) **',
                       'Middle Button': '** No Change (Passthrough) **',
                       'Right Button': '** No Change (Passthrough) **',
                       'Wheel Down': '** No Change (Passthrough) **',
                       'Wheel Up': '** No Change (Passthrough) **'},
        'description': 'Stock Trading & Analytics',
        'name': 'Stock Trading & Analytics (Stockbit)',
        'process': 'Stockbit.exe'},
    {   'buttons': {   'Button 4 (Long Press)': '** No Change (Passthrough) **',
                       'Button 4 (Side Down)': 'Toggle Mute Mic (CTRL+SHIFT+m)',
                       'Button 5 (Long Press)': '** No Change (Passthrough) **',
                       'Button 5 (Side Up)': 'Toggle Deafen (CTRL+SHIFT+d)',
                       'Left Button': '** No Change (Passthrough) **',
                       'Middle Button': '** No Change (Passthrough) **',
                       'Right Button': '** No Change (Passthrough) **',
                       'Wheel Down': '** No Change (Passthrough) **',
                       'Wheel Up': '** No Change (Passthrough) **'},
        'description': 'Voice & Chat Community',
        'name': 'Voice & Chat Community (Discord)',
        'process': 'Discord.exe'},
    {   'buttons': {   'Button 4 (Long Press)': '** No Change (Passthrough) **',
                       'Button 4 (Side Down)': 'Toggle Audio Mute (ALT+a)',
                       'Button 5 (Long Press)': '** No Change (Passthrough) **',
                       'Button 5 (Side Up)': 'Toggle Video Camera (ALT+v)',
                       'Left Button': '** No Change (Passthrough) **',
                       'Middle Button': '** No Change (Passthrough) **',
                       'Right Button': '** No Change (Passthrough) **',
                       'Wheel Down': '** No Change (Passthrough) **',
                       'Wheel Up': '** No Change (Passthrough) **'},
        'description': 'Video Conferencing',
        'name': 'Video Conferencing (Zoom Workplace)',
        'process': 'Zoom.exe'},
    {   'buttons': {   'Button 4 (Long Press)': '** No Change (Passthrough) **',
                       'Button 4 (Side Down)': 'Start/Stop Recording (F9)',
                       'Button 5 (Long Press)': '** No Change (Passthrough) **',
                       'Button 5 (Side Up)': 'Save Replay Buffer (F10)',
                       'Left Button': '** No Change (Passthrough) **',
                       'Middle Button': '** No Change (Passthrough) **',
                       'Right Button': '** No Change (Passthrough) **',
                       'Wheel Down': '** No Change (Passthrough) **',
                       'Wheel Up': '** No Change (Passthrough) **'},
        'description': 'Streaming & Recording',
        'name': 'Streaming & Recording (OBS Studio)',
        'process': 'obs64.exe'},
    {   'buttons': {   'Button 4 (Long Press)': '** No Change (Passthrough) **',
                       'Button 4 (Side Down)': 'Android Back (ESC)',
                       'Button 5 (Long Press)': '** No Change (Passthrough) **',
                       'Button 5 (Side Up)': 'Android Home (HOME)',
                       'Left Button': '** No Change (Passthrough) **',
                       'Middle Button': 'Android Recent Apps (F2)',
                       'Right Button': '** No Change (Passthrough) **',
                       'Wheel Down': '** No Change (Passthrough) **',
                       'Wheel Up': '** No Change (Passthrough) **'},
        'description': 'Android Emulator',
        'name': 'Android Emulator (MSI App Player)',
        'process': 'HD-Player.exe'},
    {   'buttons': {   'Button 4 (Long Press)': '** No Change (Passthrough) **',
                       'Button 4 (Side Down)': 'Refresh Devices (F5)',
                       'Button 5 (Long Press)': '** No Change (Passthrough) **',
                       'Button 5 (Side Up)': 'Send File (ENTER)',
                       'Left Button': '** No Change (Passthrough) **',
                       'Middle Button': '** No Change (Passthrough) **',
                       'Right Button': '** No Change (Passthrough) **',
                       'Wheel Down': '** No Change (Passthrough) **',
                       'Wheel Up': '** No Change (Passthrough) **'},
        'description': 'Cross-Device Transfer',
        'name': 'Cross-Device Transfer (LocalSend)',
        'process': 'localsend_app.exe'},
    {   'buttons': {   'Button 4 (Long Press)': '** No Change (Passthrough) **',
                       'Button 4 (Side Down)': 'Extract To (F5)',
                       'Button 5 (Long Press)': '** No Change (Passthrough) **',
                       'Button 5 (Side Up)': 'Up Folder Level (BACKSPACE)',
                       'Left Button': '** No Change (Passthrough) **',
                       'Middle Button': '** No Change (Passthrough) **',
                       'Right Button': '** No Change (Passthrough) **',
                       'Wheel Down': '** No Change (Passthrough) **',
                       'Wheel Up': '** No Change (Passthrough) **'},
        'description': 'Archive Manager',
        'name': 'Archive Manager (7-Zip)',
        'process': '7zFM.exe'},
    {   'buttons': {   'Button 4 (Long Press)': '** No Change (Passthrough) **',
                       'Button 4 (Side Down)': 'Start Download (ENTER)',
                       'Button 5 (Long Press)': '** No Change (Passthrough) **',
                       'Button 5 (Side Up)': 'Pause Download (SPACE)',
                       'Left Button': '** No Change (Passthrough) **',
                       'Middle Button': '** No Change (Passthrough) **',
                       'Right Button': '** No Change (Passthrough) **',
                       'Wheel Down': '** No Change (Passthrough) **',
                       'Wheel Up': '** No Change (Passthrough) **'},
        'description': 'Internet Download Manager',
        'name': 'Internet Download Manager (IDM)',
        'process': 'IDMan.exe'},
    {   'buttons': {   'Button 4 (Long Press)': '** No Change (Passthrough) **',
                       'Button 4 (Side Down)': '** No Change (Passthrough) **',
                       'Button 5 (Long Press)': '** No Change (Passthrough) **',
                       'Button 5 (Side Up)': '** No Change (Passthrough) **',
                       'Left Button': '** No Change (Passthrough) **',
                       'Middle Button': '** No Change (Passthrough) **',
                       'Right Button': '** No Change (Passthrough) **',
                       'Wheel Down': '** No Change (Passthrough) **',
                       'Wheel Up': '** No Change (Passthrough) **'},
        'description': 'FPS Gaming (Direct Input)',
        'name': 'FPS Gaming (Direct Input) (Point Blank)',
        'process': 'PointBlank.exe'},
    {   'buttons': {   'Button 4 (Long Press)': '** No Change (Passthrough) **',
                       'Button 4 (Side Down)': '** No Change (Passthrough) **',
                       'Button 5 (Long Press)': '** No Change (Passthrough) **',
                       'Button 5 (Side Up)': '** No Change (Passthrough) **',
                       'Left Button': '** No Change (Passthrough) **',
                       'Middle Button': '** No Change (Passthrough) **',
                       'Right Button': '** No Change (Passthrough) **',
                       'Wheel Down': '** No Change (Passthrough) **',
                       'Wheel Up': '** No Change (Passthrough) **'},
        'description': 'Roblox Gaming',
        'name': 'Roblox Gaming (Roblox)',
        'process': 'RobloxPlayerBeta.exe'}]

DEFAULT_CONFIG = {
    "version": "1.0.0",
    "general": {
        "start_with_windows": True,
        "minimize_to_tray_on_close": True,
        "notify_on_device_switch": True,
        "notify_on_profile_switch": True,
        "auto_follow_profile_in_gui": True,
        "game_auto_bypass": True,
        "game_blacklist": [
            "pointblank.exe",
            "valorant.exe",
            "cs2.exe",
            "robloxplayerbeta.exe",
            "msiappplayer.exe",
            "gta5.exe"
        ]
    },
    "profiles": DEFAULT_PROFILES,
    "modules": {
        "smart_remap": {
            "enabled": True,
            "hold_threshold_ms": 250
        },
        "smooth_scroll": {
            "enabled": True,
            "inertia_factor": 0.88,
            "free_spin_simulation": True,
            "reverse_direction": False
        },
        "device_switcher": {
            "enabled": True,
            "trigger_button": "middle_hold",
            "hold_threshold_ms": 260,
            "active_device_index": 0,
            "devices": [
                {"id": 1, "name": "KIKY (PC Ini)", "ip": "127.0.0.1", "port": 15100, "is_local": True},
                {"id": 2, "name": "Laptop Kantor", "ip": "192.168.1.102", "port": 15100, "is_local": False},
                {"id": 3, "name": "Device 3", "ip": "192.168.1.103", "port": 15100, "is_local": False}
            ]
        },
        "canvas_pan_360": {
            "enabled": False,
            "trigger": "button4_drag"
        },
        "anywhere_window_drag": {
            "enabled": True,
            "trigger": "Alt+LeftClick"
        },
        "taskbar_scroll_volume": {
            "enabled": True,
            "volume_step": 2
        },
        "middle_click_pin_ontop": {
            "enabled": True
        },
        "universal_mic_mute": {
            "enabled": False,
            "shortcut": "Shift+MiddleClick"
        },
        "multi_monitor_teleport": {
            "enabled": False,
            "shortcut": "Ctrl+MiddleClick"
        },
        "ai_action_ring": {
            "enabled": False,
            "trigger": "button5_double_click"
        }
    }
}

def get_config_path() -> str:
    if getattr(sys, 'frozen', False):
        base_dir = os.path.dirname(sys.executable)
    else:
        base_dir = os.path.dirname(os.path.abspath(__file__))
    return os.path.join(base_dir, "OmniMouse.json")

def load_config() -> dict:
    path = get_config_path()
    if os.path.exists(path):
        try:
            with open(path, "r", encoding="utf-8") as f:
                data = json.load(f)
                if "profiles" not in data or not data["profiles"]:
                    data["profiles"] = DEFAULT_PROFILES
                for k, v in DEFAULT_CONFIG.items():
                    if k not in data:
                        data[k] = v
                return data
        except Exception:
            return DEFAULT_CONFIG.copy()
    save_config(DEFAULT_CONFIG)
    return DEFAULT_CONFIG.copy()


def sync_windows_startup(enabled: bool):
    import winreg
    key_path = r"Software\Microsoft\Windows\CurrentVersion\Run"
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, key_path, 0, winreg.KEY_SET_VALUE) as k:
            if enabled:
                exe_path = sys.executable if getattr(sys, 'frozen', False) else os.path.abspath(sys.argv[0])
                winreg.SetValueEx(k, "OmniMouse", 0, winreg.REG_SZ, f'"{exe_path}"')
            else:
                try:
                    winreg.DeleteValue(k, "OmniMouse")
                except FileNotFoundError:
                    pass
    except Exception as e:
        print(f"Startup sync error: {e}")

def save_config(config: dict) -> bool:
    path = get_config_path()
    try:
        with open(path, "w", encoding="utf-8") as f:
            json.dump(config, f, indent=2, ensure_ascii=False)
        auto_start = config.get("general", {}).get("start_with_windows", True)
        sync_windows_startup(auto_start)
        return True
    except Exception as e:
        print(f"Error saving config: {e}")
        return False
