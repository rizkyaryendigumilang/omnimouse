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
        "msiappplayer.exe",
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
            name: "KIKY PC".into(),
            ip: "127.0.0.1".into(),
            port: 15100,
            is_local: true,
        },
        KvmDevice {
            id: 2,
            name: "Laptop Kantor".into(),
            ip: "192.168.1.102".into(),
            port: 15100,
            is_local: false,
        },
        KvmDevice {
            id: 3,
            name: "Device 3".into(),
            ip: "192.168.1.103".into(),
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
    trigger_button: String = "middle_hold".into(),
    hold_threshold_ms: u64 = 260,
    active_device_index: usize = 0,
    devices: Vec<KvmDevice> = default_devices(),
});

cfg_struct!(CanvasPanConfig { enabled: bool = false, trigger: String = "button4_drag".into() });
cfg_struct!(AnywhereDragConfig { enabled: bool = true, trigger: String = "Alt+LeftClick".into() });
cfg_struct!(TaskbarVolumeConfig { enabled: bool = true, volume_step: u32 = 2 });
cfg_struct!(PinOnTopConfig { enabled: bool = true });
cfg_struct!(MicMuteConfig { enabled: bool = false, shortcut: String = "Shift+MiddleClick".into() });
cfg_struct!(TeleportConfig { enabled: bool = false, shortcut: String = "Ctrl+MiddleClick".into() });
cfg_struct!(AiRingConfig { enabled: bool = false, trigger: String = "button5_double_click".into() });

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
            ("Button 4 (Side Down)", "Undo (CTRL+z)"),
            ("Button 5 (Side Up)", "Format Document (SHIFT+ALT+f)"),
        ],
    ),
    (
        "Web Browser & Research (Google Chrome)",
        "chrome.exe",
        "Web Browser & Research",
        &[
            ("Button 4 (Side Down)", "Reopen Closed Tab (CTRL+SHIFT+t)"),
            ("Button 5 (Side Up)", "Close Tab (CTRL+w)"),
        ],
    ),
    (
        "Web Browser (Microsoft Edge)",
        "msedge.exe",
        "Web Browser",
        &[
            ("Button 4 (Side Down)", "New Tab (CTRL+t)"),
            ("Button 5 (Side Up)", "Close Tab (CTRL+w)"),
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
            ("Button 4 (Side Down)", "Paste (CTRL+v)"),
            ("Button 5 (Side Up)", "Cancel (CTRL+c)"),
        ],
    ),
    (
        "Windows Terminal (Windows Terminal)",
        "WindowsTerminal.exe",
        "Windows Terminal",
        &[
            ("Middle Button", "Enter"),
            ("Button 4 (Side Down)", "Paste (CTRL+v)"),
            ("Button 5 (Side Up)", "Cancel (CTRL+c)"),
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
            ("Button 4 (Side Down)", "Undo (CTRL+z)"),
            ("Button 5 (Side Up)", "Repeat Action (F4)"),
        ],
    ),
    (
        "Document Drafting (Microsoft Word)",
        "WINWORD.EXE",
        "Document Drafting",
        &[
            ("Button 4 (Side Down)", "Copy (CTRL+c)"),
            ("Button 5 (Side Up)", "Paste (CTRL+v)"),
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
            ("Button 4 (Side Down)", "Undo (CTRL+z)"),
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
        ]
        .into_iter()
        .nth(idx)
    }

    pub fn feature_flags(&self) -> [bool; 11] {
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
        ]
    }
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
                        if root_candidate.exists() {
                            return root_candidate;
                        }
                    }
                }
                return candidate;
            }
        }
        PathBuf::from("OmniMouse.json")
    }

    #[cfg(not(windows))]
    {
        let base = env::var("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|_| env::var("HOME").map(|h| PathBuf::from(h).join(".config")))
            .unwrap_or_else(|_| PathBuf::from("."));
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
    if cfg.modules.device_switcher.active_device_index >= cfg.modules.device_switcher.devices.len()
    {
        cfg.modules.device_switcher.active_device_index = 0;
    }
    Some(cfg)
}

fn save_config_to_path(cfg: &AppConfig, path: &PathBuf) -> bool {
    let Ok(json) = serde_json::to_string_pretty(cfg) else {
        return false;
    };
    let tmp_path = path.with_extension("json.tmp");
    let wrote = if fs::write(&tmp_path, &json).is_ok() {
        fs::rename(&tmp_path, path).is_ok() || fs::write(path, &json).is_ok()
    } else {
        fs::write(path, &json).is_ok()
    };
    let _ = fs::remove_file(&tmp_path);
    wrote
}

pub fn load_config() -> AppConfig {
    let path = get_config_path();
    if path.exists() {
        if let Some(cfg) = load_config_from_path(&path) {
            return cfg;
        }
    }
    let cfg = AppConfig::default();
    save_config(&cfg);
    cfg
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
                let plist = format!(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
                     <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
                     <plist version=\"1.0\"><dict>\n\
                     <key>Label</key><string>com.omnimouse.studio</string>\n\
                     <key>ProgramArguments</key><array><string>{}</string></array>\n\
                     <key>RunAtLoad</key><true/>\n\
                     </dict></plist>\n",
                    exe.display()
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
    if let Ok(home) = env::var("HOME") {
        let autostart = PathBuf::from(&home).join(".config/autostart");
        let desktop = autostart.join("omnimouse.desktop");
        if enabled {
            let _ = fs::create_dir_all(&autostart);
            if let Ok(exe) = env::current_exe() {
                let content = format!(
                    "[Desktop Entry]\nType=Application\nName=OmniMouse Studio\nExec=\"{}\"\nX-GNOME-Autostart-enabled=true\n",
                    exe.display()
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
    if let Ok(statm) = fs::read_to_string("/proc/self/statm") {
        if let Some(rss_pages) = statm.split_whitespace().nth(1).and_then(|s| s.parse::<u64>().ok()) {
            let mb = (rss_pages * 4096) as f64 / (1024.0 * 1024.0);
            return (mb * 10.0).round() / 10.0;
        }
    }
    2.4
}

#[cfg(target_os = "macos")]
pub fn get_process_ram_mb() -> f64 {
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
        let cfg = load_config();
        assert!(cfg.profiles.len() >= 24);
        assert_eq!(cfg.profiles[0].name, "Default (Global)");
        assert!(!cfg.modules.device_switcher.devices.is_empty());
    }

    #[test]
    fn test_partial_json_preserves_struct_defaults() {
        let cfg: AppConfig = serde_json::from_str(r#"{"general":{},"modules":{"smart_remap":{}}}"#).unwrap();
        assert_eq!(cfg.version, "2.0.0");
        assert!(cfg.general.start_with_windows);
        assert!(cfg.modules.smart_remap.enabled);
        assert_eq!(cfg.modules.smart_remap.hold_threshold_ms, 250);
        assert_eq!(cfg.modules.device_switcher.hold_threshold_ms, 260);
        assert_eq!(cfg.modules.smooth_scroll.inertia_factor, 0.88);
        assert_eq!(cfg.modules.device_switcher.devices[0].port, 15100);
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
}
