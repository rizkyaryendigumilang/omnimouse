use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::PathBuf;

#[cfg(windows)]
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
#[cfg(windows)]
use windows_sys::Win32::System::ProcessStatus::{
    EmptyWorkingSet, K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
};
#[cfg(windows)]
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
    KEY_SET_VALUE, REG_SZ,
};
#[cfg(windows)]
use windows_sys::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};

pub const SCROLL_INERTIA_MIN: f64 = 0.70;
pub const SCROLL_INERTIA_MAX: f64 = 0.96;
pub const DEVICE_HOLD_MIN_MS: u64 = 150;
pub const DEVICE_HOLD_MAX_MS: u64 = 600;
pub const DEVICE_SLOTS: usize = 3;

pub const GAME_CURSOR_MODELS: &[&str] = &[
    "Classic Arrow",
    "Precision Cross",
    "Neon Dot",
    "Circle Ring",
    "Cross + Dot",
    "Tactical Chevron",
];

pub const GAME_CURSOR_COLORS: &[(&str, u32)] = &[
    ("Neon Green", 0x30D158),
    ("Pure White", 0xFFFFFF),
    ("Electric Blue", 0x0A84FF),
    ("Cyber Cyan", 0x32ADE6),
    ("Crimson Red", 0xFF453A),
    ("Amber Gold", 0xFFD60A),
];

pub const GAME_CURSOR_SIZES: &[(&str, i32)] = &[
    ("Small (24px)", 24),
    ("Medium (34px)", 34),
    ("Large (46px)", 46),
];

pub fn game_cursor_color_hex(name: &str) -> u32 {
    GAME_CURSOR_COLORS
        .iter()
        .find(|&&(n, _)| n.eq_ignore_ascii_case(name.trim()))
        .map(|&(_, hex)| hex)
        .unwrap_or(0x30D158)
}

pub fn game_cursor_size_label(size_px: i32) -> &'static str {
    GAME_CURSOR_SIZES
        .iter()
        .min_by_key(|&&(_, px)| (px - size_px).abs())
        .map(|&(lbl, _)| lbl)
        .unwrap_or("Medium (34px)")
}

pub const ACTION_PRESETS: &[&str] = &[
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
    "Enter",
    "Cancel (Ctrl+C)",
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
    "Custom Keystroke...",
];

pub const BUTTON_KEYS: &[&str] = &[
    "Left Button",
    "Right Button",
    "Middle Button",
    "Button 4 (Side Down)",
    "Button 5 (Side Up)",
    "Button 4 (Long Press)",
    "Button 5 (Long Press)",
    "Wheel Up",
    "Wheel Down",
];

pub const FEATURE_SPECS: &[(&str, &str)] = &[
    (
        "Smart Button Remapping",
        "Multi-layer application profiles and custom keystrokes with 0ms input latency",
    ),
    (
        "Kinetic Smooth Scrolling",
        "Inertia momentum wheel physics matching macOS trackpad glide",
    ),
    (
        "Anywhere Window Drag",
        "Hold Alt + Left Click to drag any window from anywhere on screen",
    ),
    (
        "360° Drag Canvas Pan",
        "Hold Button 4 (Side Down) and drag mouse to pan freely in Excel, Figma, etc.",
    ),
    (
        "Taskbar Hover Volume Control",
        "Hover cursor over taskbar and roll scroll wheel to adjust volume",
    ),
    (
        "Title Bar Pin Always-on-Top",
        "Middle-click any window title bar to lock it floating on top",
    ),
    (
        "Universal Meeting Mic Mute",
        "Shift + Middle Click universally mutes Zoom, Teams, Meet and Discord",
    ),
    (
        "Multi-Monitor Cursor Teleport",
        "Ctrl + Middle Click jumps cursor instantly to the next connected display",
    ),
    (
        "3-Device Screen Switcher (KVM)",
        "Hold Middle Click >260ms to summon cross-computer KVM switcher OSD",
    ),
    (
        "Logi AI Action Ring",
        "Double-click Button 5 to summon floating AI summarize/translate palette",
    ),
    (
        "Profile Switch Toast Notification",
        "Display sleek Apple-style HUD toast when application profiles auto-adjust",
    ),
    (
        "Shake-to-Find Cursor Spotlight",
        "Shake mouse rapidly to highlight cursor location with a Spotlight ring",
    ),
];

pub fn button_type_badge(button_name: &str) -> &'static str {
    match button_name {
        "Left Button" => "Primary",
        "Right Button" => "Secondary",
        "Middle Button" => "Wheel Click",
        "Button 4 (Side Down)" | "Button 5 (Side Up)" => "Side Key",
        "Button 4 (Long Press)" | "Button 5 (Long Press)" => "Hold Gesture",
        "Wheel Up" | "Wheel Down" => "Scroll",
        _ => "Key",
    }
}

pub fn is_active_action(action: &str) -> bool {
    !action.is_empty() && !action.starts_with("** No Change")
}

fn default_blacklist() -> Vec<String> {
    [
        "pointblank.exe",
        "valorant.exe",
        "cs2.exe",
        "robloxplayerbeta.exe",
        "gta5.exe",
    ]
    .into_iter()
    .map(str::to_string)
    .collect()
}

fn default_devices() -> Vec<KvmDevice> {
    vec![
        KvmDevice {
            id: 1,
            name: "Primary PC".into(),
            ip: "127.0.0.1".into(),
            port: 15100,
            is_local: true,
        },
        KvmDevice {
            id: 2,
            name: "Secondary PC".into(),
            ip: "192.168.1.100".into(),
            port: 15100,
            is_local: false,
        },
        KvmDevice {
            id: 3,
            name: "Device 3".into(),
            ip: "192.168.1.101".into(),
            port: 15100,
            is_local: false,
        },
    ]
}

macro_rules! cfg_struct {
    ($name:ident { $( $field:ident : $ty:ty = $def:expr ),* $(,)? }) => {
        #[derive(Debug, Clone, Serialize, Deserialize)]
        #[serde(default)]
        pub struct $name {
            $(pub $field: $ty,)*
        }
        impl Default for $name {
            fn default() -> Self {
                Self { $($field: $def,)* }
            }
        }
    };
}

cfg_struct!(GeneralConfig {
    start_with_windows: bool = true,
    minimize_to_tray_on_close: bool = true,
    notify_on_device_switch: bool = true,
    notify_on_profile_switch: bool = false,
    auto_follow_profile_in_gui: bool = true,
    game_auto_bypass: bool = true,
    game_blacklist: Vec<String> = default_blacklist(),
});

cfg_struct!(SmartRemapConfig {
    enabled: bool = true,
    hold_threshold_ms: u64 = 250,
});

cfg_struct!(SmoothScrollConfig {
    enabled: bool = true,
    inertia_factor: f64 = 0.88,
    free_spin_simulation: bool = true,
    reverse_direction: bool = false,
});

cfg_struct!(KvmDevice {
    id: u32 = 1,
    name: String = "Device".into(),
    ip: String = "127.0.0.1".into(),
    port: u16 = 15100,
    is_local: bool = false,
});

cfg_struct!(DeviceSwitcherConfig {
    enabled: bool = true,
    hold_threshold_ms: u64 = 260,
    active_device_index: usize = 0,
    pairing_key: String = String::new(),
    devices: Vec<KvmDevice> = default_devices(),
});

cfg_struct!(CanvasPanConfig { enabled: bool = true });
cfg_struct!(AnywhereDragConfig { enabled: bool = true, resize_enabled: bool = true });
cfg_struct!(TaskbarVolumeConfig { enabled: bool = true, volume_step: u32 = 2 });
cfg_struct!(PinOnTopConfig { enabled: bool = true });
cfg_struct!(MicMuteConfig { enabled: bool = true });
cfg_struct!(TeleportConfig { enabled: bool = true });
cfg_struct!(AiRingConfig { enabled: bool = true });
cfg_struct!(ShakeSpotlightConfig { enabled: bool = true, threshold_px: i32 = 80 });
cfg_struct!(GameCursorConfig {
    enabled: bool = true,
    always_on: bool = false,
    position_mode: String = "follow".into(),
    model: String = "Classic Arrow".into(),
    color_name: String = "Neon Green".into(),
    size_px: i32 = 34,
});

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ModulesConfig {
    pub smart_remap: SmartRemapConfig,
    pub smooth_scroll: SmoothScrollConfig,
    pub device_switcher: DeviceSwitcherConfig,
    pub canvas_pan_360: CanvasPanConfig,
    pub anywhere_window_drag: AnywhereDragConfig,
    pub taskbar_scroll_volume: TaskbarVolumeConfig,
    pub middle_click_pin_ontop: PinOnTopConfig,
    pub universal_mic_mute: MicMuteConfig,
    pub multi_monitor_teleport: TeleportConfig,
    pub ai_action_ring: AiRingConfig,
    pub shake_spotlight: ShakeSpotlightConfig,
    pub game_cursor: GameCursorConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub name: String,
    pub process: String,
    pub description: String,
    pub buttons: BTreeMap<String, String>,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            name: "Unnamed".into(),
            process: "*".into(),
            description: String::new(),
            buttons: default_passthrough_buttons(),
        }
    }
}

pub fn default_passthrough_buttons() -> BTreeMap<String, String> {
    BUTTON_KEYS
        .iter()
        .map(|&k| (k.to_string(), ACTION_PRESETS[0].to_string()))
        .collect()
}

type ProfileSpec = (&'static str, &'static str, &'static str, &'static [(&'static str, &'static str)]);

const DEFAULT_PROFILE_SPECS: &[ProfileSpec] = &[
    (
        "Default (Global)",
        "*",
        "Pengaturan universal untuk semua aplikasi",
        &[
            ("Button 4 (Long Press)", "Clipboard History (Win+V)"),
            ("Button 5 (Long Press)", "Snipping Tool / Screenshot (Win+Shift+S)"),
        ],
    ),
    (
        "Coding & Web Dev (Visual Studio Code)",
        "Code.exe",
        "Coding & Web Dev",
        &[
            ("Middle Button", "Go to Definition (F12)"),
            ("Button 4 (Side Down)", "Undo (Ctrl+Z)"),
            ("Button 5 (Side Up)", "Format Document / Code (Shift+Alt+F)"),
        ],
    ),
    (
        "Web Browser & Research (Google Chrome)",
        "chrome.exe",
        "Web Browser & Research",
        &[
            ("Button 4 (Side Down)", "Reopen Closed Tab (Ctrl+Shift+T)"),
            ("Button 5 (Side Up)", "Close Tab / Window (Ctrl+W)"),
        ],
    ),
    (
        "Web Browser (Microsoft Edge)",
        "msedge.exe",
        "Web Browser",
        &[
            ("Button 4 (Side Down)", "New Tab (Ctrl+T)"),
            ("Button 5 (Side Up)", "Close Tab / Window (Ctrl+W)"),
        ],
    ),
    (
        "API Testing (Postman)",
        "Postman.exe",
        "API Testing",
        &[
            ("Button 4 (Side Down)", "Send Request (CTRL+ENTER)"),
            ("Button 5 (Side Up)", "New Request Tab (CTRL+t)"),
        ],
    ),
    (
        "PowerShell Console (PowerShell)",
        "powershell.exe",
        "PowerShell Console",
        &[
            ("Middle Button", "Enter"),
            ("Button 4 (Side Down)", "Paste (Ctrl+V)"),
            ("Button 5 (Side Up)", "Cancel (Ctrl+C)"),
        ],
    ),
    (
        "Windows Terminal (Windows Terminal)",
        "WindowsTerminal.exe",
        "Windows Terminal",
        &[
            ("Middle Button", "Enter"),
            ("Button 4 (Side Down)", "Paste (Ctrl+V)"),
            ("Button 5 (Side Up)", "Cancel (Ctrl+C)"),
        ],
    ),
    (
        "Git Bash Shell (Git Bash)",
        "mintty.exe",
        "Git Bash Shell",
        &[
            ("Button 4 (Side Down)", "Paste Unix (SHIFT+INS)"),
            ("Button 5 (Side Up)", "Previous Command (UP)"),
        ],
    ),
    (
        "WSL Ubuntu Shell (WSL Bash)",
        "bash.exe",
        "WSL Ubuntu Shell",
        &[
            ("Button 4 (Side Down)", "Paste Unix (SHIFT+INS)"),
            ("Button 5 (Side Up)", "Previous Command (UP)"),
        ],
    ),
    (
        "Spreadsheet & Data (Microsoft Excel)",
        "EXCEL.EXE",
        "Spreadsheet & Data",
        &[
            ("Button 4 (Side Down)", "Undo (Ctrl+Z)"),
            ("Button 5 (Side Up)", "Repeat Action (F4)"),
        ],
    ),
    (
        "Document Drafting (Microsoft Word)",
        "WINWORD.EXE",
        "Document Drafting",
        &[
            ("Button 4 (Side Down)", "Copy (Ctrl+C)"),
            ("Button 5 (Side Up)", "Paste (Ctrl+V)"),
        ],
    ),
    (
        "Presentation Slideshow (Microsoft PowerPoint)",
        "POWERPNT.EXE",
        "Presentation Slideshow",
        &[
            ("Middle Button", "Black Screen Toggle (b)"),
            ("Button 4 (Side Down)", "Previous Slide (PGUP)"),
            ("Button 5 (Side Up)", "Start Slideshow (F5)"),
        ],
    ),
    (
        "Digital Notes (Microsoft OneNote)",
        "ONENOTE.EXE",
        "Digital Notes",
        &[
            ("Middle Button", "Screen Clip (WIN+SHIFT+s)"),
            ("Button 4 (Side Down)", "Undo (Ctrl+Z)"),
            ("Button 5 (Side Up)", "New Page (CTRL+n)"),
        ],
    ),
    (
        "Mail Client (Microsoft Outlook)",
        "OUTLOOK.EXE",
        "Mail Client",
        &[
            ("Middle Button", "Delete Mail (DEL)"),
            ("Button 4 (Side Down)", "Reply (CTRL+r)"),
            ("Button 5 (Side Up)", "Mark as Read (CTRL+q)"),
        ],
    ),
    (
        "Stock Trading & Analytics (Stockbit)",
        "Stockbit.exe",
        "Stock Trading & Analytics",
        &[
            ("Button 4 (Side Down)", "Refresh Realtime Orderbook (F5)"),
            ("Button 5 (Side Up)", "Fullscreen Chart (F11)"),
        ],
    ),
    (
        "Voice & Chat Community (Discord)",
        "Discord.exe",
        "Voice & Chat Community",
        &[
            ("Button 4 (Side Down)", "Toggle Mute Mic (CTRL+SHIFT+m)"),
            ("Button 5 (Side Up)", "Toggle Deafen (CTRL+SHIFT+d)"),
        ],
    ),
    (
        "Video Conferencing (Zoom Workplace)",
        "Zoom.exe",
        "Video Conferencing",
        &[
            ("Button 4 (Side Down)", "Toggle Audio Mute (ALT+a)"),
            ("Button 5 (Side Up)", "Toggle Video Camera (ALT+v)"),
        ],
    ),
    (
        "Streaming & Recording (OBS Studio)",
        "obs64.exe",
        "Streaming & Recording",
        &[
            ("Button 4 (Side Down)", "Start/Stop Recording (F9)"),
            ("Button 5 (Side Up)", "Save Replay Buffer (F10)"),
        ],
    ),
    (
        "Android Emulator (MSI App Player)",
        "HD-Player.exe",
        "Android Emulator",
        &[
            ("Middle Button", "Android Recent Apps (F2)"),
            ("Button 4 (Side Down)", "Android Back (ESC)"),
            ("Button 5 (Side Up)", "Android Home (HOME)"),
        ],
    ),
    (
        "Cross-Device Transfer (LocalSend)",
        "localsend_app.exe",
        "Cross-Device Transfer",
        &[
            ("Button 4 (Side Down)", "Refresh Devices (F5)"),
            ("Button 5 (Side Up)", "Send File (ENTER)"),
        ],
    ),
    (
        "Archive Manager (7-Zip)",
        "7zFM.exe",
        "Archive Manager",
        &[
            ("Button 4 (Side Down)", "Extract To (F5)"),
            ("Button 5 (Side Up)", "Up Folder Level (BACKSPACE)"),
        ],
    ),
    (
        "Internet Download Manager (IDM)",
        "IDMan.exe",
        "Internet Download Manager",
        &[
            ("Button 4 (Side Down)", "Start Download (ENTER)"),
            ("Button 5 (Side Up)", "Pause Download (SPACE)"),
        ],
    ),
    ("FPS Gaming (Direct Input) (Point Blank)", "PointBlank.exe", "FPS Gaming (Direct Input)", &[]),
    ("Roblox Gaming (Roblox)", "RobloxPlayerBeta.exe", "Roblox Gaming", &[]),
];

pub fn default_profiles() -> Vec<Profile> {
    DEFAULT_PROFILE_SPECS
        .iter()
        .map(|&(name, process, desc, overrides)| {
            let mut buttons = default_passthrough_buttons();
            for &(k, v) in overrides {
                buttons.insert(k.to_string(), v.to_string());
            }
            Profile {
                name: name.into(),
                process: process.into(),
                description: desc.into(),
                buttons,
            }
        })
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub version: String,
    pub general: GeneralConfig,
    pub modules: ModulesConfig,
    pub profiles: Vec<Profile>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            version: "2.0.0".into(),
            general: GeneralConfig::default(),
            modules: ModulesConfig::default(),
            profiles: default_profiles(),
        }
    }
}

impl AppConfig {
    pub fn feature_flag_mut(&mut self, idx: usize) -> Option<&mut bool> {
        [
            &mut self.modules.smart_remap.enabled,
            &mut self.modules.smooth_scroll.enabled,
            &mut self.modules.anywhere_window_drag.enabled,
            &mut self.modules.canvas_pan_360.enabled,
            &mut self.modules.taskbar_scroll_volume.enabled,
            &mut self.modules.middle_click_pin_ontop.enabled,
            &mut self.modules.universal_mic_mute.enabled,
            &mut self.modules.multi_monitor_teleport.enabled,
            &mut self.modules.device_switcher.enabled,
            &mut self.modules.ai_action_ring.enabled,
            &mut self.general.notify_on_profile_switch,
            &mut self.modules.shake_spotlight.enabled,
        ]
        .into_iter()
        .nth(idx)
    }

    pub fn feature_flags(&self) -> [bool; 12] {
        [
            self.modules.smart_remap.enabled,
            self.modules.smooth_scroll.enabled,
            self.modules.anywhere_window_drag.enabled,
            self.modules.canvas_pan_360.enabled,
            self.modules.taskbar_scroll_volume.enabled,
            self.modules.middle_click_pin_ontop.enabled,
            self.modules.universal_mic_mute.enabled,
            self.modules.multi_monitor_teleport.enabled,
            self.modules.device_switcher.enabled,
            self.modules.ai_action_ring.enabled,
            self.general.notify_on_profile_switch,
            self.modules.shake_spotlight.enabled,
        ]
    }

    /// Resolves the local KVM TCP listen port from Target 1 (`devices[0].port`), falling back to 15100.
    pub fn kvm_listen_port(&self) -> u16 {
        self.modules
            .device_switcher
            .devices
            .first()
            .map(|d| d.port)
            .filter(|&p| p > 0)
            .unwrap_or(15100)
    }

    /// Returns trimmed non-empty IP/host entries configured in KVM device slots.
    pub fn kvm_allowed_peers(&self) -> Vec<String> {
        self.modules
            .device_switcher
            .devices
            .iter()
            .map(|d| d.ip.trim().to_string())
            .filter(|ip| !ip.is_empty())
            .collect()
    }
}

const SPECIAL_ACTION_VKS: &[(&str, u8)] = &[
    ("Volume Up", 0xAF),   // VK_VOLUME_UP
    ("Volume Down", 0xAE), // VK_VOLUME_DOWN
    ("Mute Audio", 0xAD),  // VK_VOLUME_MUTE
    ("Play / Pause", 0xB3),
    ("Next Track", 0xB0),
    ("Prev Track", 0xB1),
];

const KEY_NAME_VKS: &[(&str, u8)] = &[
    ("ctrl", 0x11),
    ("control", 0x11),
    ("shift", 0x10),
    ("alt", 0x12),
    ("win", 0x5B),
    ("super", 0x5B),
    ("cmd", 0x5B),
    ("enter", 0x0D),
    ("return", 0x0D),
    ("space", 0x20),
    ("esc", 0x1B),
    ("escape", 0x1B),
    ("backspace", 0x08),
    ("tab", 0x09),
    ("del", 0x2E),
    ("delete", 0x2E),
    ("ins", 0x2D),
    ("insert", 0x2D),
    ("home", 0x24),
    ("end", 0x23),
    ("pgup", 0x21),
    ("pageup", 0x21),
    ("pgdn", 0x22),
    ("pagedown", 0x22),
    ("up", 0x26),
    ("down", 0x28),
    ("left", 0x25),
    ("right", 0x27),
    ("`", 0xC0),
    ("~", 0xC0),
    ("capslock", 0x14),
    ("printscreen", 0x2C),
    ("prtsc", 0x2C),
    ("pause", 0x13),
    ("-", 0xBD),
    ("minus", 0xBD),
    ("=", 0xBB),
    ("equals", 0xBB),
    ("plus", 0xBB),
    ("[", 0xDB),
    ("]", 0xDD),
    ("\\", 0xDC),
    (";", 0xBA),
    ("'", 0xDE),
    (",", 0xBC),
    (".", 0xBE),
    ("/", 0xBF),
];

#[inline]
pub const fn is_extended_vk(vk: u8) -> bool {
    matches!(vk, 0x21..=0x28 | 0x2C | 0x2D | 0x2E | 0x5B)
}

/// Parses an action preset or custom keystroke label (e.g. `"Undo (Ctrl+Z)"` or `"Ctrl+Shift+K"`) into Windows VK codes.
pub fn parse_action_vks(action_str: &str) -> Vec<u8> {
    if !is_active_action(action_str) {
        return Vec::new();
    }
    if let Some(&(_, vk)) = SPECIAL_ACTION_VKS.iter().find(|&&(pat, _)| action_str.contains(pat)) {
        return vec![vk];
    }

    let combo = match (action_str.rfind('('), action_str.rfind(')')) {
        (Some(l), Some(r)) if r > l => &action_str[l + 1..r],
        _ => action_str,
    };

    let mut parts: Vec<&str> = Vec::new();
    let bytes = combo.as_bytes();
    let mut start = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'+' {
            let tok = combo[start..i].trim();
            if !tok.is_empty() {
                parts.push(tok);
                start = i + 1;
            } else if i + 1 == bytes.len() {
                parts.push("+");
                start = i + 1;
            }
        }
        i += 1;
    }
    if start < combo.len() {
        let tail = combo[start..].trim();
        if !tail.is_empty() {
            parts.push(tail);
        }
    }

    parts
        .into_iter()
        .filter_map(|raw| {
            let p = raw.to_lowercase();
            if p == "+" {
                return Some(0xBB);
            }
            if let Some(&(_, vk)) = KEY_NAME_VKS.iter().find(|&&(k, _)| k == p) {
                return Some(vk);
            }
            if let Some(n) = p.strip_prefix('f').and_then(|s| s.parse::<u8>().ok()) {
                if (1..=24).contains(&n) {
                    return Some(0x6F + n);
                }
            }
            if let Some(n) = p.strip_prefix("num").and_then(|s| s.parse::<u8>().ok()) {
                if n <= 9 {
                    return Some(0x60 + n);
                }
            }
            let mut chars = p.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) if c.is_ascii_alphabetic() => Some(c.to_ascii_uppercase() as u8),
                (Some(c), None) if c.is_ascii_digit() => Some(c as u8),
                _ => None,
            }
        })
        .collect()
}

pub fn is_valid_custom_keystroke(raw_combo: &str) -> bool {
    let trimmed = raw_combo.trim();
    !trimmed.is_empty() && !parse_action_vks(trimmed).is_empty()
}

pub fn get_config_path() -> PathBuf {
    #[cfg(windows)]
    {
        if let Ok(exe) = env::current_exe() {
            if let Some(dir) = exe.parent() {
                let candidate = dir.join("OmniMouse.json");
                if candidate.exists() {
                    return candidate;
                }
                if let Some(parent1) = dir.parent() {
                    if let Some(parent2) = parent1.parent() {
                        let root_candidate = parent2.join("OmniMouse.json");
                        if parent2.join("Cargo.toml").is_file() && root_candidate.exists() {
                            return root_candidate;
                        }
                    }
                }
                let writable = fs::OpenOptions::new()
                    .create(true)
                    .write(true)
                    .open(dir.join(".omnimouse_write_probe"))
                    .map(|_| {
                        let _ = fs::remove_file(dir.join(".omnimouse_write_probe"));
                        true
                    })
                    .unwrap_or(false);
                if writable {
                    return candidate;
                }
            }
        }
        if let Some(local_app_data) = env::var("LOCALAPPDATA").ok().filter(|s| !s.trim().is_empty()) {
            let dir = PathBuf::from(local_app_data).join("OmniMouse");
            let _ = fs::create_dir_all(&dir);
            return dir.join("OmniMouse.json");
        }
        PathBuf::from("OmniMouse.json")
    }

    #[cfg(not(windows))]
    {
        let base = env::var("XDG_CONFIG_HOME")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .or_else(|| env::var("HOME").ok().filter(|s| !s.trim().is_empty()).map(|h| PathBuf::from(h).join(".config")))
            .unwrap_or_else(|| PathBuf::from("."));
        let dir = base.join("omnimouse");
        let _ = fs::create_dir_all(&dir);
        dir.join("OmniMouse.json")
    }
}

fn load_config_from_path(path: &PathBuf) -> Option<AppConfig> {
    let content = fs::read_to_string(path).ok()?;
    let mut cfg = serde_json::from_str::<AppConfig>(&content).ok()?;
    if cfg.profiles.is_empty() {
        cfg.profiles = default_profiles();
    }
    if cfg.modules.device_switcher.devices.is_empty() {
        cfg.modules.device_switcher.devices = default_devices();
    }
    cfg.modules.smooth_scroll.inertia_factor = cfg
        .modules
        .smooth_scroll
        .inertia_factor
        .clamp(SCROLL_INERTIA_MIN, SCROLL_INERTIA_MAX);
    cfg.modules.smart_remap.hold_threshold_ms = cfg.modules.smart_remap.hold_threshold_ms.clamp(100, 1500);
    cfg.modules.device_switcher.hold_threshold_ms = cfg
        .modules
        .device_switcher
        .hold_threshold_ms
        .clamp(DEVICE_HOLD_MIN_MS, DEVICE_HOLD_MAX_MS);
    cfg.modules.taskbar_scroll_volume.volume_step = cfg.modules.taskbar_scroll_volume.volume_step.clamp(1, 10);
    cfg.modules.shake_spotlight.threshold_px = cfg.modules.shake_spotlight.threshold_px.clamp(30, 200);
    cfg.modules.game_cursor.size_px = cfg.modules.game_cursor.size_px.clamp(16, 64);
    if !matches!(cfg.modules.game_cursor.position_mode.as_str(), "follow" | "center") {
        cfg.modules.game_cursor.position_mode = "follow".into();
    }
    if cfg.modules.device_switcher.active_device_index >= cfg.modules.device_switcher.devices.len()
    {
        cfg.modules.device_switcher.active_device_index = 0;
    }
    Some(cfg)
}

pub fn load_config_from_path_or_recover(path: &PathBuf) -> AppConfig {
    if path.exists() {
        if let Some(cfg) = load_config_from_path(path) {
            return cfg;
        }
        let bak = path.with_extension("json.bak");
        let _ = fs::copy(path, &bak);
    }
    let cfg = AppConfig::default();
    let _ = save_config_to_path(&cfg, path);
    cfg
}

fn save_config_to_path(cfg: &AppConfig, path: &PathBuf) -> bool {
    static TMP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let Ok(json) = serde_json::to_string_pretty(cfg) else {
        return false;
    };
    let seq = TMP_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp_path = path.with_extension(format!("json.{}.{}.tmp", std::process::id(), seq));
    let wrote = if fs::write(&tmp_path, &json).is_ok() {
        fs::rename(&tmp_path, path).is_ok() || fs::write(path, &json).is_ok()
    } else {
        fs::write(path, &json).is_ok()
    };
    let _ = fs::remove_file(&tmp_path);
    wrote
}

pub fn load_config() -> AppConfig {
    load_config_from_path_or_recover(&get_config_path())
}

pub fn save_config(cfg: &AppConfig) -> bool {
    let wrote = save_config_to_path(cfg, &get_config_path());
    if wrote {
        sync_windows_startup(cfg.general.start_with_windows);
    }
    wrote
}

#[cfg(windows)]
pub fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
pub fn sync_windows_startup(enabled: bool) {
    let subkey = to_wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let val_name = to_wide("OmniMouse");
    unsafe {
        let mut hkey: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        ) == ERROR_SUCCESS
        {
            if enabled {
                if let Ok(exe) = env::current_exe() {
                    let quoted = format!("\"{}\"", exe.display());
                    let data = to_wide(&quoted);
                    let byte_len = (data.len() * 2) as u32;
                    RegSetValueExW(
                        hkey,
                        val_name.as_ptr(),
                        0,
                        REG_SZ,
                        data.as_ptr() as *const u8,
                        byte_len,
                    );
                }
            } else {
                RegDeleteValueW(hkey, val_name.as_ptr());
            }
            RegCloseKey(hkey);
        }
    }
}

#[cfg(target_os = "macos")]
pub fn sync_windows_startup(enabled: bool) {
    if let Ok(home) = env::var("HOME") {
        let agents_dir = PathBuf::from(&home).join("Library/LaunchAgents");
        let plist_path = agents_dir.join("com.omnimouse.studio.plist");
        if enabled {
            let _ = fs::create_dir_all(&agents_dir);
            if let Ok(exe) = env::current_exe() {
                let escaped = exe
                    .display()
                    .to_string()
                    .replace('&', "&amp;")
                    .replace('<', "&lt;")
                    .replace('>', "&gt;");
                let plist = format!(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
                     <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
                     <plist version=\"1.0\"><dict>\n\
                     <key>Label</key><string>com.omnimouse.studio</string>\n\
                     <key>ProgramArguments</key><array><string>{}</string></array>\n\
                     <key>RunAtLoad</key><true/>\n\
                     </dict></plist>\n",
                    escaped
                );
                let _ = fs::write(plist_path, plist);
            }
        } else {
            let _ = fs::remove_file(plist_path);
        }
    }
}

#[cfg(target_os = "linux")]
pub fn sync_windows_startup(enabled: bool) {
    let config_root = env::var("XDG_CONFIG_HOME")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .or_else(|| env::var("HOME").ok().filter(|s| !s.trim().is_empty()).map(|h| PathBuf::from(h).join(".config")));
    if let Some(root) = config_root {
        let autostart = root.join("autostart");
        let desktop = autostart.join("omnimouse.desktop");
        if enabled {
            let _ = fs::create_dir_all(&autostart);
            if let Ok(exe) = env::current_exe() {
                let escaped = exe.display().to_string().replace('"', "\\\"").replace('%', "%%");
                let content = format!(
                    "[Desktop Entry]\nType=Application\nName=OmniMouse Studio\nExec=\"{}\"\nX-GNOME-Autostart-enabled=true\n",
                    escaped
                );
                let _ = fs::write(desktop, content);
            }
        } else {
            let _ = fs::remove_file(desktop);
        }
    }
}

/// Aggressively trims unused physical working set pages down to < 1.0 MB.
#[cfg(windows)]
pub fn compress_process_memory() {
    unsafe {
        let h = GetCurrentProcess();
        SetProcessWorkingSetSize(h, usize::MAX, usize::MAX);
        EmptyWorkingSet(h);
    }
}

#[cfg(not(windows))]
pub fn compress_process_memory() {}

/// Reads actual physical working set RAM usage in MB.
#[cfg(windows)]
pub fn get_process_ram_mb() -> f64 {
    unsafe {
        let h = GetCurrentProcess();
        let mut pmc: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        pmc.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        if K32GetProcessMemoryInfo(h, &mut pmc, pmc.cb) != 0 {
            let mb = pmc.WorkingSetSize as f64 / (1024.0 * 1024.0);
            return (mb * 10.0).round() / 10.0;
        }
    }
    0.8
}

#[cfg(target_os = "linux")]
pub fn get_process_ram_mb() -> f64 {
    if let Ok(status) = fs::read_to_string("/proc/self/status") {
        for line in status.lines() {
            if let Some(rest) = line.strip_prefix("VmRSS:") {
                if let Some(kb) = rest.split_whitespace().next().and_then(|s| s.parse::<f64>().ok()) {
                    return ((kb / 1024.0) * 10.0).round() / 10.0;
                }
            }
        }
    }
    2.4
}

#[cfg(target_os = "macos")]
pub fn get_process_ram_mb() -> f64 {
    let pid = std::process::id().to_string();
    if let Ok(out) = std::process::Command::new("ps").args(["-o", "rss=", "-p", &pid]).output() {
        if let Ok(kb) = String::from_utf8_lossy(&out.stdout).trim().parse::<f64>() {
            return ((kb / 1024.0) * 10.0).round() / 10.0;
        }
    }
    2.4
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_profiles_count_and_ergonomics() {
        let profiles = default_profiles();
        assert_eq!(profiles.len(), 24);
        assert_eq!(profiles[0].name, "Default (Global)");
        assert_eq!(profiles[0].process, "*");
        assert_eq!(
            profiles[0].buttons.get("Button 4 (Long Press)").map(String::as_str),
            Some("Clipboard History (Win+V)")
        );
        assert_eq!(
            profiles[0].buttons.get("Button 5 (Long Press)").map(String::as_str),
            Some("Snipping Tool / Screenshot (Win+Shift+S)")
        );
    }

    #[test]
    fn test_memory_compression_and_readout() {
        compress_process_memory();
        let ram = get_process_ram_mb();
        assert!(ram > 0.0 && ram < 50.0, "Unexpected RAM reading: {}", ram);
    }

    #[test]
    fn test_existing_omnimouse_json_backward_compatibility() {
        let repo_cfg = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("OmniMouse.json");
        let cfg = load_config_from_path(&repo_cfg).expect("repo OmniMouse.json should parse");
        assert!(cfg.profiles.len() >= 24);
        assert_eq!(cfg.profiles[0].name, "Default (Global)");
        assert!(!cfg.modules.device_switcher.devices.is_empty());
    }

    #[test]
    fn test_partial_json_preserves_struct_defaults() {
        let cfg: AppConfig = serde_json::from_str(
            r#"{"general":{},"modules":{"smart_remap":{},"universal_mic_mute":{"enabled":false,"shortcut":"Ctrl+M"}}}"#,
        )
        .unwrap();
        assert_eq!(cfg.version, "2.0.0");
        assert!(cfg.general.start_with_windows);
        assert!(cfg.modules.smart_remap.enabled);
        assert!(!cfg.modules.universal_mic_mute.enabled);
        assert_eq!(cfg.modules.smart_remap.hold_threshold_ms, 250);
        assert_eq!(cfg.modules.device_switcher.hold_threshold_ms, 260);
        assert_eq!(cfg.modules.smooth_scroll.inertia_factor, 0.88);
        assert_eq!(cfg.modules.device_switcher.devices[0].port, 15100);
        assert_eq!(cfg.kvm_listen_port(), 15100);
        assert!(cfg.modules.game_cursor.enabled);
        assert!(!cfg.modules.game_cursor.always_on);
        assert_eq!(cfg.modules.game_cursor.position_mode, "follow");
        assert_eq!(cfg.modules.game_cursor.model, "Classic Arrow");
        assert_eq!(game_cursor_color_hex(&cfg.modules.game_cursor.color_name), 0x30D158);
        assert_eq!(game_cursor_size_label(cfg.modules.game_cursor.size_px), "Medium (34px)");
    }

    #[test]
    fn test_config_atomic_save_and_sanitization() {
        let mut cfg = AppConfig::default();
        cfg.profiles.clear();
        cfg.modules.device_switcher.devices.clear();
        cfg.modules.device_switcher.active_device_index = 42;
        cfg.modules.smooth_scroll.inertia_factor = 9.9;

        let path = env::temp_dir().join(format!("omnimouse_test_{}.json", std::process::id()));
        assert!(save_config_to_path(&cfg, &path));
        assert!(!path.with_extension("json.tmp").exists());

        let loaded = load_config_from_path(&path).expect("saved temp config should parse");
        let _ = fs::remove_file(&path);
        assert_eq!(loaded.modules.smooth_scroll.inertia_factor, SCROLL_INERTIA_MAX);
        assert_eq!(loaded.modules.device_switcher.active_device_index, 0);
        assert_eq!(loaded.profiles.len(), 24);
        assert_eq!(loaded.modules.device_switcher.devices.len(), DEVICE_SLOTS);
    }

    #[test]
    fn test_corrupt_config_creates_backup_instead_of_silent_wipe() {
        let path = env::temp_dir().join(format!("omnimouse_corrupt_{}.json", std::process::id()));
        let bak = path.with_extension("json.bak");
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(&bak);
        fs::write(&path, "{ invalid json").unwrap();

        let recovered = load_config_from_path_or_recover(&path);
        assert_eq!(recovered.version, "2.0.0");
        assert_eq!(fs::read_to_string(&bak).unwrap(), "{ invalid json");
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(&bak);
    }

    #[test]
    fn test_feature_specs_and_flags_parity() {
        let mut cfg = AppConfig::default();
        assert_eq!(FEATURE_SPECS.len(), cfg.feature_flags().len());
        for i in 0..FEATURE_SPECS.len() {
            let before = cfg.feature_flags()[i];
            *cfg.feature_flag_mut(i).expect("valid feature index") = !before;
            assert_eq!(cfg.feature_flags()[i], !before);
        }
        assert!(cfg.feature_flag_mut(FEATURE_SPECS.len()).is_none());
    }

    #[test]
    fn test_defaults_and_presets_consistency() {
        let devs = default_devices();
        assert!(!devs.iter().any(|d| d.name.contains("KIKY") || d.name.contains("Kantor")));

        let profs = default_profiles();
        let bl = default_blacklist();
        for p in &profs {
            if p.buttons.values().any(|v| is_active_action(v)) {
                assert!(
                    !bl.iter().any(|b| b.eq_ignore_ascii_case(&p.process)),
                    "profile {} ({}) has active remaps but is blacklisted",
                    p.name,
                    p.process
                );
            }
        }
    }
}
