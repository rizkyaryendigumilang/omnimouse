//! OmniMouse Studio — Native macOS & Linux GUI (macOS Sequoia Solid Dark Design System)
//! Exact color, layout, and feature parity with the Windows Win32/GDI+ edition.

use crate::config::{
    button_type_badge, default_passthrough_buttons, game_cursor_size_label,
    is_valid_custom_keystroke, save_config, AppConfig, KvmDevice, Profile, ACTION_PRESETS,
    BUTTON_KEYS, FEATURE_SPECS, GAME_CURSOR_COLORS, GAME_CURSOR_MODELS, GAME_CURSOR_SIZES,
    SCROLL_INERTIA_MAX, SCROLL_INERTIA_MIN,
};
use crate::network_kvm::{
    discover_peers, get_hostname, get_local_ips, ping_target, DiscoveredPeer, KVMManager,
    KVM_DEFAULT_PORT,
};
use eframe::egui::{self, Color32, RichText, Rounding, Stroke, Vec2};
use std::sync::{Arc, Mutex, RwLock};
use std::thread;
use std::time::{Duration, Instant};

const BG_WINDOW: Color32 = Color32::from_rgb(0x1A, 0x1A, 0x1D);
const BG_SIDEBAR: Color32 = Color32::from_rgb(0x14, 0x14, 0x16);
const BG_SIDEBAR_ACTIVE: Color32 = Color32::from_rgb(0x22, 0x22, 0x26);
const BG_CARD: Color32 = Color32::from_rgb(0x22, 0x22, 0x26);
const BG_CARD_ROW: Color32 = Color32::from_rgb(0x26, 0x26, 0x2B);
const BG_INPUT: Color32 = Color32::from_rgb(0x16, 0x16, 0x19);
const BORDER_SUBTLE: Color32 = Color32::from_rgb(0x28, 0x28, 0x2E);
const BORDER_CARD: Color32 = Color32::from_rgb(0x30, 0x30, 0x36);
const TEXT_PRIMARY: Color32 = Color32::WHITE;
const TEXT_SECONDARY: Color32 = Color32::from_rgb(0x8E, 0x8E, 0x93);
const TEXT_MUTED: Color32 = Color32::from_rgb(0x63, 0x63, 0x66);
const ACCENT_BLUE: Color32 = Color32::from_rgb(0x0A, 0x84, 0xFF);
const ACCENT_GREEN: Color32 = Color32::from_rgb(0x30, 0xD1, 0x58);
const ACCENT_RED: Color32 = Color32::from_rgb(0xFF, 0x45, 0x3A);
const TOGGLE_OFF: Color32 = Color32::from_rgb(0x39, 0x39, 0x3D);

#[derive(Clone, Copy, PartialEq, Eq)]
enum TabId {
    Remap,
    Features,
    Scroll,
    Devices,
    Games,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PingState {
    Idle,
    Pinging,
    Online,
    Offline,
}

pub fn run_unix_gui(cfg: Arc<RwLock<AppConfig>>, kvm: Arc<KVMManager>) {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("OmniMouse Studio")
            .with_inner_size([1000.0, 720.0])
            .with_min_inner_size([940.0, 660.0]),
        ..Default::default()
    };

    let _ = eframe::run_native(
        "OmniMouse Studio",
        options,
        Box::new(move |cc| {
            let mut visuals = egui::Visuals::dark();
            visuals.panel_fill = BG_WINDOW;
            visuals.window_fill = BG_CARD;
            visuals.extreme_bg_color = BG_INPUT;
            visuals.widgets.noninteractive.bg_fill = BG_CARD;
            visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
            visuals.widgets.inactive.bg_fill = BG_CARD_ROW;
            visuals.widgets.hovered.bg_fill = Color32::from_rgb(0x2D, 0x2D, 0x33);
            visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT_BLUE);
            visuals.selection.bg_fill = ACCENT_BLUE;
            cc.egui_ctx.set_visuals(visuals);
            Ok(Box::new(UnixOmniMouseApp::new(cfg, kvm)))
        }),
    );
}

struct UnixOmniMouseApp {
    cfg: Arc<RwLock<AppConfig>>,
    _kvm: Arc<KVMManager>,
    active_tab: TabId,
    selected_profile_idx: usize,
    draft_profiles: Vec<Profile>,
    draft_inertia: f64,
    draft_devices: Vec<KvmDevice>,
    draft_device_hold_ms: u64,
    draft_pairing_key: String,
    blacklist_buf: String,
    new_profile_open: bool,
    new_profile_name: String,
    new_profile_proc: String,
    local_hostname: String,
    local_primary_ip: String,
    ping_states: Arc<Mutex<[PingState; 3]>>,
    discover_result: Arc<Mutex<Option<Vec<DiscoveredPeer>>>>,
    is_scanning: bool,
    discover_msg: Option<String>,
    pending_delete_idx: Option<usize>,
    edit_profile_idx: Option<usize>,
    edit_profile_name: String,
    edit_profile_proc: String,
    custom_keystroke_btn: Option<String>,
    custom_keystroke_buf: String,
    custom_keystroke_err: Option<String>,
    pending_reset_defaults: bool,
    saved_until: Option<Instant>,
}

impl UnixOmniMouseApp {
    fn new(cfg: Arc<RwLock<AppConfig>>, kvm: Arc<KVMManager>) -> Self {
        let (
            draft_profiles,
            draft_inertia,
            draft_devices,
            draft_device_hold_ms,
            draft_pairing_key,
            blacklist_buf,
        ) = cfg
            .read()
            .map(|c| {
                (
                    c.profiles.clone(),
                    c.modules.smooth_scroll.inertia_factor,
                    c.modules.device_switcher.devices.clone(),
                    c.modules.device_switcher.hold_threshold_ms,
                    c.modules.device_switcher.pairing_key.clone(),
                    c.general.game_blacklist.join("\n"),
                )
            })
            .unwrap_or_else(|_| (Vec::new(), 0.88, Vec::new(), 260, String::new(), String::new()));
        let ips = get_local_ips();
        let primary_ip = ips.first().cloned().unwrap_or_else(|| "127.0.0.1".into());
        Self {
            cfg,
            _kvm: kvm,
            active_tab: TabId::Remap,
            selected_profile_idx: 0,
            draft_profiles,
            draft_inertia,
            draft_devices,
            draft_device_hold_ms,
            draft_pairing_key,
            blacklist_buf,
            new_profile_open: false,
            new_profile_name: String::new(),
            new_profile_proc: String::new(),
            local_hostname: get_hostname(),
            local_primary_ip: primary_ip,
            ping_states: Arc::new(Mutex::new([PingState::Idle; 3])),
            discover_result: Arc::new(Mutex::new(None)),
            is_scanning: false,
            discover_msg: None,
            pending_delete_idx: None,
            edit_profile_idx: None,
            edit_profile_name: String::new(),
            edit_profile_proc: String::new(),
            custom_keystroke_btn: None,
            custom_keystroke_buf: String::new(),
            custom_keystroke_err: None,
            pending_reset_defaults: false,
            saved_until: None,
        }
    }

    fn save(&mut self) {
        if let Ok(c) = self.cfg.read() {
            save_config(&c);
        }
        self.saved_until = Some(Instant::now() + Duration::from_millis(1200));
    }

    fn sync_kvm(&self) {
        if let Ok(c) = self.cfg.read() {
            self._kvm.sync_server(
                c.modules.device_switcher.enabled,
                c.kvm_listen_port(),
                c.modules.device_switcher.pairing_key.clone(),
                c.kvm_allowed_peers(),
            );
        }
    }

    fn is_saved_flashing(&self) -> bool {
        self.saved_until
            .map(|t| Instant::now() < t)
            .unwrap_or(false)
    }

    fn apple_toggle(ui: &mut egui::Ui, on: &mut bool) -> bool {
        let desired_size = Vec2::new(44.0, 24.0);
        let (rect, response) = ui.allocate_exact_size(desired_size, egui::Sense::click());
        let clicked = response.clicked();
        if clicked {
            *on = !*on;
        }
        if ui.is_rect_visible(rect) {
            let track_col = if *on { ACCENT_GREEN } else { TOGGLE_OFF };
            let radius = rect.height() * 0.5;
            ui.painter().rect_filled(rect, Rounding::same(radius), track_col);
            let thumb_r = radius - 2.5;
            let cx = if *on {
                rect.right() - radius
            } else {
                rect.left() + radius
            };
            ui.painter().circle_filled(
                egui::pos2(cx, rect.center().y),
                thumb_r,
                Color32::WHITE,
            );
        }
        clicked
    }

    fn card_frame() -> egui::Frame {
        egui::Frame::none()
            .fill(BG_CARD)
            .stroke(Stroke::new(1.0_f32, BORDER_CARD))
            .inner_margin(egui::Margin::symmetric(18.0, 14.0))
            .rounding(Rounding::same(4.0))
    }

    fn page_header(ui: &mut egui::Ui, title: &str) {
        ui.label(RichText::new(title).size(20.0).strong().color(TEXT_PRIMARY));
        ui.add_space(10.0);
    }

    fn toggle_row(ui: &mut egui::Ui, title: &str, desc: &str, val: &mut bool) -> bool {
        let mut clicked = false;
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(title).strong().size(12.5).color(TEXT_PRIMARY));
                ui.label(RichText::new(desc).size(11.0).color(TEXT_SECONDARY));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                clicked = Self::apple_toggle(ui, val);
            });
        });
        ui.separator();
        clicked
    }

    fn save_btn(&self, ui: &mut egui::Ui, label: &str) -> bool {
        let (txt, bg) = if self.is_saved_flashing() {
            ("✓ Saved", ACCENT_GREEN)
        } else {
            (label, ACCENT_BLUE)
        };
        ui.add(egui::Button::new(RichText::new(txt).color(TEXT_PRIMARY)).fill(bg))
            .clicked()
    }
}

impl eframe::App for UnixOmniMouseApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.is_saved_flashing() || self.is_scanning {
            ctx.request_repaint_after(Duration::from_millis(120));
        }

        // Apply pending auto-discover results
        let discovered = self
            .discover_result
            .lock()
            .ok()
            .and_then(|mut g| g.take());
        if let Some(peers) = discovered {
            self.is_scanning = false;
            if peers.is_empty() {
                self.discover_msg = Some(
                    "No other OmniMouse devices responded. Ensure OmniMouse is running on the same Wi-Fi or Bluetooth PAN."
                        .into(),
                );
            } else {
                for (idx, p) in peers.iter().take(2).enumerate() {
                    if let Some(slot) = self.draft_devices.get_mut(idx + 1) {
                        slot.name = p.name.clone();
                        slot.ip = p.ip.clone();
                    }
                }
                self.discover_msg = Some(format!(
                    "Discovered {} OmniMouse device(s) and auto-filled target IPs. Click Save Devices Configuration to apply.",
                    peers.len()
                ));
            }
        }

        // Left Sidebar
        egui::SidePanel::left("sidebar")
            .exact_width(240.0)
            .resizable(false)
            .frame(
                egui::Frame::none()
                    .fill(BG_SIDEBAR)
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                    .inner_margin(egui::Margin::symmetric(14.0, 20.0)),
            )
            .show(ctx, |ui| {
                ui.label(
                    RichText::new("OmniMouse")
                        .size(18.0)
                        .strong()
                        .color(TEXT_PRIMARY),
                );
                ui.add_space(18.0);

                let tabs = [
                    (TabId::Remap, "⌘  Buttons & Remap"),
                    (TabId::Features, "✦  Core Superpowers"),
                    (TabId::Scroll, "≋  Scroll Physics"),
                    (TabId::Devices, "☍  Cross-Device KVM"),
                    (TabId::Games, "⛊  Game Bypass"),
                ];
                for (tid, lbl) in tabs {
                    let active = self.active_tab == tid;
                    let fill = if active { BG_SIDEBAR_ACTIVE } else { BG_SIDEBAR };
                    let text_col = if active { TEXT_PRIMARY } else { TEXT_SECONDARY };
                    let btn = egui::Button::new(RichText::new(lbl).size(13.0).color(text_col))
                        .fill(fill)
                        .stroke(Stroke::NONE)
                        .min_size(Vec2::new(210.0, 36.0));
                    if ui.add(btn).clicked() {
                        self.active_tab = tid;
                    }
                    ui.add_space(3.0);
                }
            });

        // Right Main Viewport
        egui::CentralPanel::default()
            .frame(
                egui::Frame::none()
                    .fill(BG_WINDOW)
                    .inner_margin(egui::Margin::symmetric(26.0, 20.0)),
            )
            .show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        ui.label(
                            RichText::new("ℹ Local mouse hooks, remapping & Superpowers require Windows. Edits here sync OmniMouse.json & KVM receiver.")
                                .size(11.0)
                                .color(TEXT_MUTED),
                        );
                        ui.add_space(6.0);
                        match self.active_tab {
                            TabId::Remap => self.ui_remap(ui),
                            TabId::Features => self.ui_features(ui),
                            TabId::Scroll => self.ui_scroll(ui),
                            TabId::Devices => self.ui_devices(ui, ctx),
                            TabId::Games => self.ui_games(ui),
                        }
                    });
            });

        // New Profile Modal
        if self.new_profile_open {
            egui::Window::new("New Application Profile")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label("Application Profile Name (e.g. Photoshop):");
                    ui.text_edit_singleline(&mut self.new_profile_name);
                    ui.add_space(8.0);
                    ui.label("Target Executable Name (e.g. Photoshop):");
                    ui.text_edit_singleline(&mut self.new_profile_proc);
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() {
                            self.new_profile_open = false;
                        }
                        if ui
                            .add(egui::Button::new("Create").fill(ACCENT_BLUE))
                            .clicked()
                            && !self.new_profile_name.trim().is_empty()
                        {
                            let name = self.new_profile_name.trim().to_string();
                            let proc_name = if self.new_profile_proc.trim().is_empty() {
                                "*".to_string()
                            } else {
                                self.new_profile_proc.trim().to_string()
                            };
                            let new_prof = Profile {
                                name: name.clone(),
                                process: proc_name,
                                description: format!("Custom profile for {}", name),
                                buttons: default_passthrough_buttons(),
                            };
                            self.draft_profiles.push(new_prof.clone());
                            self.selected_profile_idx = self.draft_profiles.len().saturating_sub(1);
                            if let Ok(mut c) = self.cfg.write() {
                                c.profiles = self.draft_profiles.clone();
                            }
                            self.save();
                            self.new_profile_name.clear();
                            self.new_profile_proc.clear();
                            self.new_profile_open = false;
                        }
                    });
                });
        }
        if let Some(del_idx) = self.pending_delete_idx {
            let prof_label = self
                .draft_profiles
                .get(del_idx)
                .map(|p| p.name.clone())
                .unwrap_or_default();
            egui::Window::new("Confirm Delete Profile")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label(format!("Remove profile '{}'?", prof_label));
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() {
                            self.pending_delete_idx = None;
                        }
                        if ui.add(egui::Button::new("Delete").fill(ACCENT_RED)).clicked() {
                            if del_idx > 0 && del_idx < self.draft_profiles.len() {
                                self.draft_profiles.remove(del_idx);
                                self.selected_profile_idx = del_idx.saturating_sub(1);
                                if let Ok(mut c) = self.cfg.write() {
                                    c.profiles = self.draft_profiles.clone();
                                }
                                self.save();
                            }
                            self.pending_delete_idx = None;
                        }
                    });
                });
        }

        if let Some(p_idx) = self.edit_profile_idx {
            egui::Window::new("Edit Application Profile")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label("Application Profile Name:");
                    ui.text_edit_singleline(&mut self.edit_profile_name);
                    ui.add_space(8.0);
                    ui.label("Target Process or title:Match (e.g. code or title:Figma):");
                    if p_idx == 0 {
                        ui.label(RichText::new("Global default keeps '*' target.").size(11.0).color(TEXT_MUTED));
                    } else {
                        ui.text_edit_singleline(&mut self.edit_profile_proc);
                    }
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() {
                            self.edit_profile_idx = None;
                        }
                        if ui
                            .add(egui::Button::new("Save").fill(ACCENT_BLUE))
                            .clicked()
                            && !self.edit_profile_name.trim().is_empty()
                        {
                            let new_name = self.edit_profile_name.trim().to_string();
                            let new_proc = if p_idx == 0 || self.edit_profile_proc.trim().is_empty() {
                                "*".to_string()
                            } else {
                                self.edit_profile_proc.trim().to_string()
                            };
                            if let Some(prof) = self.draft_profiles.get_mut(p_idx) {
                                prof.name = new_name;
                                prof.process = new_proc;
                            }
                            if let Ok(mut c) = self.cfg.write() {
                                c.profiles = self.draft_profiles.clone();
                            }
                            self.save();
                            self.edit_profile_idx = None;
                        }
                    });
                });
        }

        if let Some(btn_key) = self.custom_keystroke_btn.clone() {
            egui::Window::new("Custom Keystroke")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label(format!("Enter keystroke combo for {} (e.g. Ctrl+Shift+K):", btn_key));
                    ui.text_edit_singleline(&mut self.custom_keystroke_buf);
                    if let Some(err) = &self.custom_keystroke_err {
                        ui.add_space(4.0);
                        ui.label(RichText::new(err).size(11.5).color(ACCENT_RED));
                    }
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() {
                            self.custom_keystroke_btn = None;
                            self.custom_keystroke_err = None;
                        }
                        if ui.add(egui::Button::new("Set").fill(ACCENT_BLUE)).clicked() {
                            let raw = self.custom_keystroke_buf.trim();
                            if !is_valid_custom_keystroke(raw) {
                                self.custom_keystroke_err = Some(if raw.is_empty() {
                                    "Enter a keystroke combo (e.g. Ctrl+Shift+K, Alt+F4).".into()
                                } else {
                                    "Unrecognized key. Try Ctrl+Shift+K, Alt+F4, Win+Tab, F1-F12.".into()
                                });
                            } else {
                                let combo = format!("Custom ({})", raw);
                                if let Some(prof) = self.draft_profiles.get_mut(self.selected_profile_idx) {
                                    prof.buttons.insert(btn_key.clone(), combo);
                                }
                                self.custom_keystroke_btn = None;
                                self.custom_keystroke_err = None;
                            }
                        }
                    });
                });
        }

        if self.pending_reset_defaults {
            egui::Window::new("Reset Defaults")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.label("Reset all profiles, remaps, superpowers, scroll dynamics, KVM settings, and game settings to factory defaults?");
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() {
                            self.pending_reset_defaults = false;
                        }
                        if ui.add(egui::Button::new("Reset").fill(ACCENT_RED)).clicked() {
                            let def = AppConfig::default();
                            self.draft_profiles = def.profiles.clone();
                            self.draft_inertia = def.modules.smooth_scroll.inertia_factor;
                            self.draft_devices = def.modules.device_switcher.devices.clone();
                            self.draft_device_hold_ms = def.modules.device_switcher.hold_threshold_ms;
                            self.draft_pairing_key = def.modules.device_switcher.pairing_key.clone();
                            self.blacklist_buf = def.general.game_blacklist.join("\n");
                            self.selected_profile_idx = 0;
                            if let Ok(mut c) = self.cfg.write() {
                                *c = def;
                            }
                            self.sync_kvm();
                            self.save();
                            self.pending_reset_defaults = false;
                        }
                    });
                });
        }
    }
}

impl UnixOmniMouseApp {
    fn ui_remap(&mut self, ui: &mut egui::Ui) {
        Self::page_header(ui, "Buttons & Profile Remapping");

        if self.selected_profile_idx >= self.draft_profiles.len() {
            self.selected_profile_idx = 0;
        }

        Self::card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("ACTIVE APPLICATION PROFILE")
                        .size(11.0)
                        .strong()
                        .color(TEXT_MUTED),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new("● Config Sync Only (Windows Hook)")
                            .size(11.0)
                            .color(TEXT_MUTED),
                    );
                });
            });
            ui.add_space(8.0);
            let prof_names: Vec<String> = self.draft_profiles.iter().map(|p| p.name.clone()).collect();
            let cur_name = prof_names
                .get(self.selected_profile_idx)
                .cloned()
                .unwrap_or_default();
            let cur_proc = self
                .draft_profiles
                .get(self.selected_profile_idx)
                .map(|p| p.process.clone())
                .unwrap_or_else(|| "*".into());

            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("profile_select")
                    .width(340.0)
                    .selected_text(&cur_name)
                    .show_ui(ui, |ui| {
                        for (i, n) in prof_names.iter().enumerate() {
                            ui.selectable_value(&mut self.selected_profile_idx, i, n);
                        }
                    });
                ui.label(
                    RichText::new(format!("Target: {}", cur_proc))
                        .monospace()
                        .size(11.5)
                        .color(ACCENT_BLUE),
                );
                if ui.button("Edit").clicked() {
                    if let Some(prof) = self.draft_profiles.get(self.selected_profile_idx) {
                        self.edit_profile_idx = Some(self.selected_profile_idx);
                        self.edit_profile_name = prof.name.clone();
                        self.edit_profile_proc = prof.process.clone();
                    }
                }
                if ui.button("+ New Profile").clicked() {
                    self.new_profile_open = true;
                }
                if self.draft_profiles.len() > 1
                    && self.selected_profile_idx > 0
                    && ui
                        .add(egui::Button::new(RichText::new("Delete").color(ACCENT_RED)))
                        .clicked()
                {
                    self.pending_delete_idx = Some(self.selected_profile_idx);
                }
            });
        });

        ui.add_space(14.0);

        Self::card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("BUTTON ASSIGNMENTS")
                    .size(11.0)
                    .strong()
                    .color(TEXT_MUTED),
            );
            ui.add_space(8.0);
            if let Some(prof) = self.draft_profiles.get_mut(self.selected_profile_idx) {
                for &b_key in BUTTON_KEYS {
                    ui.horizontal(|ui| {
                        ui.allocate_ui_with_layout(
                            Vec2::new(250.0, 26.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.label(
                                    RichText::new(b_key).strong().size(12.5).color(TEXT_PRIMARY),
                                );
                                ui.label(
                                    RichText::new(button_type_badge(b_key))
                                        .size(10.0)
                                        .color(TEXT_MUTED),
                                );
                            },
                        );
                        let entry = prof
                            .buttons
                            .entry(b_key.to_string())
                            .or_insert_with(|| ACTION_PRESETS[0].to_string());
                        let cur_val = entry.clone();
                        egui::ComboBox::from_id_salt(b_key)
                            .width(ui.available_width().max(260.0))
                            .selected_text(cur_val.as_str())
                            .show_ui(ui, |ui| {
                                if !cur_val.is_empty() && !ACTION_PRESETS.contains(&cur_val.as_str()) {
                                    ui.selectable_value(entry, cur_val.clone(), cur_val.as_str());
                                }
                                for &preset in ACTION_PRESETS {
                                    if preset == "Custom Keystroke..." {
                                        if ui.selectable_label(false, preset).clicked() {
                                            self.custom_keystroke_btn = Some(b_key.to_string());
                                            self.custom_keystroke_buf.clear();
                                            self.custom_keystroke_err = None;
                                        }
                                    } else {
                                        ui.selectable_value(entry, preset.to_string(), preset);
                                    }
                                }
                            });
                    });
                    ui.add_space(4.0);
                }
            }
        });

        ui.add_space(12.0);
        let mut need_save = false;
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Click Apply Changes to write profile edits to OmniMouse.json.")
                    .size(11.0)
                    .color(TEXT_MUTED),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.save_btn(ui, "Apply Changes") {
                    need_save = true;
                }
                if ui.button("Reset Defaults").clicked() {
                    self.pending_reset_defaults = true;
                }
            });
        });

        if need_save {
            if let Ok(mut c) = self.cfg.write() {
                c.profiles = self.draft_profiles.clone();
            }
            self.save();
        }
    }

    fn ui_features(&mut self, ui: &mut egui::Ui) {
        Self::page_header(ui, "Core Superpowers");

        let mut changed = false;
        let mut kvm_toggled = false;
        if let Ok(mut c) = self.cfg.write() {
            Self::card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("SYSTEM MODULES & BACKGROUND SERVICES").size(11.0).strong().color(TEXT_MUTED));
                ui.add_space(8.0);
                for (idx, &(title, desc)) in FEATURE_SPECS.iter().enumerate() {
                    if let Some(flag) = c.feature_flag_mut(idx) {
                        let row_changed = Self::toggle_row(ui, title, desc, flag);
                        if row_changed {
                            changed = true;
                            if idx == 8 {
                                kvm_toggled = true;
                            }
                        }
                    }
                }
            });
            ui.add_space(12.0);
            Self::card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("GENERAL BEHAVIOR & SENSITIVITY").size(11.0).strong().color(TEXT_MUTED));
                ui.add_space(8.0);
                changed |= Self::toggle_row(ui, "Start Automatically on Sign-In", "Register LaunchAgent / autostart entry", &mut c.general.start_with_windows);
                changed |= Self::toggle_row(ui, "KVM Device Switch Toast", "Show notification when switching active KVM target", &mut c.general.notify_on_device_switch);
                changed |= Self::toggle_row(ui, "Anywhere Window Resize (Alt+RightClick)", "Allow resizing windows on Windows hosts", &mut c.modules.anywhere_window_drag.resize_enabled);
                changed |= Self::toggle_row(ui, "Automatic Game Bypass", "Suspend remaps & effects while blacklisted games are focused", &mut c.general.game_auto_bypass);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Side Button Hold Threshold (ms)").strong().color(TEXT_PRIMARY));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(egui::Slider::new(&mut c.modules.smart_remap.hold_threshold_ms, 100..=1500)).changed() {
                            changed = true;
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Taskbar Volume Step").strong().color(TEXT_PRIMARY));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(egui::Slider::new(&mut c.modules.taskbar_scroll_volume.volume_step, 1..=10)).changed() {
                            changed = true;
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Shake-to-Find Threshold (px)").strong().color(TEXT_PRIMARY));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(egui::Slider::new(&mut c.modules.shake_spotlight.threshold_px, 30..=200)).changed() {
                            changed = true;
                        }
                    });
                });
            });
        }
        if changed {
            if kvm_toggled {
                self.sync_kvm();
            }
            self.save();
        }
    }

    fn ui_scroll(&mut self, ui: &mut egui::Ui) {
        Self::page_header(ui, "Scroll Physics & Dynamics");

        let mut toggle_changed = false;
        if let Ok(mut c) = self.cfg.write() {
            Self::card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("WHEEL INERTIA & DIRECTION DYNAMICS").size(11.0).strong().color(TEXT_MUTED));
                ui.add_space(8.0);
                toggle_changed |= Self::toggle_row(
                    ui,
                    "Virtual MagSpeed Free-Spin",
                    "Detects rapid wheel flicks and continues smooth inertia glide",
                    &mut c.modules.smooth_scroll.free_spin_simulation,
                );
                toggle_changed |= Self::toggle_row(
                    ui,
                    "Natural Scroll Direction (macOS)",
                    "Inverts vertical scroll direction naturally",
                    &mut c.modules.smooth_scroll.reverse_direction,
                );
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Momentum Decay / Inertia Factor").strong().color(TEXT_PRIMARY));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add(
                            egui::Slider::new(
                                &mut self.draft_inertia,
                                SCROLL_INERTIA_MIN..=SCROLL_INERTIA_MAX,
                            )
                            .fixed_decimals(2),
                        );
                    });
                });
            });
        }
        ui.add_space(12.0);
        let mut btn_save = false;
        ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
            if self.save_btn(ui, "Save Physics Parameters") {
                btn_save = true;
            }
        });
        if btn_save {
            if let Ok(mut c) = self.cfg.write() {
                c.modules.smooth_scroll.inertia_factor = self.draft_inertia;
            }
            self.save();
        } else if toggle_changed {
            self.save();
        }
    }

    fn ui_devices(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        Self::page_header(ui, "Cross-Device Pointer Routing");

        let kvm_enabled = self
            .cfg
            .read()
            .map(|c| c.modules.device_switcher.enabled)
            .unwrap_or(true);
        let listening = self._kvm.is_listening();
        let active_port = self._kvm.listening_port();
        Self::card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (pt_txt, pt_col) = if !kvm_enabled {
                    ("● KVM Server Off".to_string(), TEXT_MUTED)
                } else if listening {
                    (format!("● Port {} Listening", active_port), ACCENT_GREEN)
                } else {
                    (format!("● Port {} Busy", active_port), ACCENT_RED)
                };
                ui.label(RichText::new(pt_txt).color(pt_col).size(11.5));
                ui.label(
                    RichText::new(format!(
                        "This PC: {} ({})",
                        self.local_hostname, self.local_primary_ip
                    ))
                    .size(11.5)
                    .color(TEXT_PRIMARY),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let lbl = if self.is_scanning {
                        "Scanning..."
                    } else {
                        "🔍 Auto-Detect Devices"
                    };
                    if ui.button(lbl).clicked() && !self.is_scanning {
                        self.is_scanning = true;
                        let out = Arc::clone(&self.discover_result);
                        let repaint_ctx = ctx.clone();
                        thread::spawn(move || {
                            let peers = discover_peers(Duration::from_millis(1500));
                            if let Ok(mut g) = out.lock() {
                                *g = Some(peers);
                            }
                            repaint_ctx.request_repaint();
                        });
                    }
                });
            });
            if let Some(ref msg) = self.discover_msg {
                ui.add_space(6.0);
                ui.label(RichText::new(msg).size(11.0).color(ACCENT_BLUE));
            }
        });

        ui.add_space(14.0);

        Self::card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("ROUTING TARGETS (3-DEVICE KVM)")
                    .size(11.0)
                    .strong()
                    .color(TEXT_MUTED),
            );
            ui.add_space(8.0);
            for (i, dev) in self.draft_devices.iter_mut().enumerate().take(3) {
                ui.horizontal(|ui| {
                    let badge = if i == 0 {
                        RichText::new("Target 1 (Local)").strong().color(ACCENT_GREEN)
                    } else {
                        RichText::new(format!("Target {}", i + 1))
                            .strong()
                            .color(ACCENT_BLUE)
                    };
                    ui.label(badge);
                    ui.label(RichText::new("Name:").color(TEXT_SECONDARY));
                    ui.add(egui::TextEdit::singleline(&mut dev.name).desired_width(120.0));
                    ui.label(RichText::new("IP:").color(TEXT_SECONDARY));
                    ui.add(egui::TextEdit::singleline(&mut dev.ip).desired_width(115.0));
                    ui.label(RichText::new("Port:").color(TEXT_SECONDARY));
                    ui.add(egui::DragValue::new(&mut dev.port).range(1..=65535));

                    if i > 0 {
                        let st = self
                            .ping_states
                            .lock()
                            .map(|g| g[i])
                            .unwrap_or(PingState::Idle);
                        match st {
                            PingState::Online => {
                                ui.label(RichText::new("✓ Online").color(ACCENT_GREEN));
                            }
                            PingState::Offline => {
                                ui.label(RichText::new("✗ Offline").color(ACCENT_RED));
                            }
                            PingState::Pinging => {
                                ui.label(RichText::new("Pinging...").color(TEXT_MUTED));
                            }
                            PingState::Idle => {}
                        }
                        if ui.button("⚡ Ping").clicked() {
                            let ip = dev.ip.clone();
                            let port = if dev.port == 0 { KVM_DEFAULT_PORT } else { dev.port };
                            let states = Arc::clone(&self.ping_states);
                            let repaint_ctx = ctx.clone();
                            if let Ok(mut g) = states.lock() {
                                g[i] = PingState::Pinging;
                            }
                            thread::spawn(move || {
                                let ok = ping_target(&ip, port, 500);
                                if let Ok(mut g) = states.lock() {
                                    g[i] = if ok {
                                        PingState::Online
                                    } else {
                                        PingState::Offline
                                    };
                                }
                                repaint_ctx.request_repaint();
                            });
                        }
                    }
                });
                ui.add_space(4.0);
            }
        });

        ui.add_space(12.0);
        Self::card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Middle Click Long-Press Duration (ms)")
                        .strong()
                        .color(TEXT_PRIMARY),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add(egui::Slider::new(&mut self.draft_device_hold_ms, 150..=600));
                });
            });
            ui.separator();
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("KVM Pairing Key (Optional)")
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                    ui.label(
                        RichText::new("Shared token required from remote PCs (if blank, only listed Target IPs are allowed)")
                            .size(11.0)
                            .color(TEXT_SECONDARY),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.draft_pairing_key).desired_width(180.0),
                    );
                });
            });
        });

        ui.add_space(12.0);
        let mut need_save = false;
        ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
            if self.save_btn(ui, "Save Devices Configuration") {
                need_save = true;
            }
        });
        if need_save {
            if let Ok(mut c) = self.cfg.write() {
                c.modules.device_switcher.devices = self.draft_devices.clone();
                c.modules.device_switcher.hold_threshold_ms = self.draft_device_hold_ms;
                c.modules.device_switcher.pairing_key = self.draft_pairing_key.trim().to_string();
            }
            self.sync_kvm();
            self.save();
        }
    }

    fn ui_games(&mut self, ui: &mut egui::Ui) {
        Self::page_header(ui, "Competitive Game Passthrough");

        let mut bypass_toggled = false;
        if let Ok(mut c) = self.cfg.write() {
            Self::card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                bypass_toggled = Self::toggle_row(
                    ui,
                    "Enable Automatic Game Bypass",
                    "Suspend remaps, scroll inertia, and Superpowers when a listed process is focused",
                    &mut c.general.game_auto_bypass,
                );
            });
            ui.add_space(10.0);

            Self::card_frame().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("GAME BYPASS CURSOR OVERLAY (WINDOWS SYNC)")
                        .size(11.0)
                        .strong()
                        .color(TEXT_MUTED),
                );
                ui.add_space(6.0);
                bypass_toggled |= Self::toggle_row(
                    ui,
                    "Enable Custom Game Cursor Overlay",
                    "Render a click-through cursor/crosshair over games with 0% input delay",
                    &mut c.modules.game_cursor.enabled,
                );
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Activation Scope:").color(TEXT_SECONDARY));
                    let scope_lbl = if c.modules.game_cursor.always_on {
                        "Always On (All Apps)"
                    } else {
                        "Blacklisted Games Only"
                    };
                    egui::ComboBox::from_id_salt("gc_scope")
                        .selected_text(scope_lbl)
                        .show_ui(ui, |ui| {
                            if ui.selectable_value(&mut c.modules.game_cursor.always_on, false, "Blacklisted Games Only").changed() {
                                bypass_toggled = true;
                            }
                            if ui.selectable_value(&mut c.modules.game_cursor.always_on, true, "Always On (All Apps)").changed() {
                                bypass_toggled = true;
                            }
                        });
                    ui.label(RichText::new("Position:").color(TEXT_SECONDARY));
                    let pos_lbl = if c.modules.game_cursor.position_mode == "center" {
                        "Center Screen Crosshair"
                    } else {
                        "Follow Mouse Cursor"
                    };
                    egui::ComboBox::from_id_salt("gc_pos")
                        .selected_text(pos_lbl)
                        .show_ui(ui, |ui| {
                            if ui.selectable_value(&mut c.modules.game_cursor.position_mode, "follow".into(), "Follow Mouse Cursor").changed() {
                                bypass_toggled = true;
                            }
                            if ui.selectable_value(&mut c.modules.game_cursor.position_mode, "center".into(), "Center Screen Crosshair").changed() {
                                bypass_toggled = true;
                            }
                        });
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Model:").color(TEXT_SECONDARY));
                    egui::ComboBox::from_id_salt("gc_model")
                        .selected_text(c.modules.game_cursor.model.as_str())
                        .show_ui(ui, |ui| {
                            for &m in GAME_CURSOR_MODELS {
                                if ui.selectable_value(&mut c.modules.game_cursor.model, m.to_string(), m).changed() {
                                    bypass_toggled = true;
                                }
                            }
                        });
                    ui.label(RichText::new("Color:").color(TEXT_SECONDARY));
                    egui::ComboBox::from_id_salt("gc_color")
                        .selected_text(c.modules.game_cursor.color_name.as_str())
                        .show_ui(ui, |ui| {
                            for &(cname, _) in GAME_CURSOR_COLORS {
                                if ui.selectable_value(&mut c.modules.game_cursor.color_name, cname.to_string(), cname).changed() {
                                    bypass_toggled = true;
                                }
                            }
                        });
                    ui.label(RichText::new("Size:").color(TEXT_SECONDARY));
                    let sz_lbl = game_cursor_size_label(c.modules.game_cursor.size_px);
                    egui::ComboBox::from_id_salt("gc_size")
                        .selected_text(sz_lbl)
                        .show_ui(ui, |ui| {
                            for &(slbl, spx) in GAME_CURSOR_SIZES {
                                if ui.selectable_value(&mut c.modules.game_cursor.size_px, spx, slbl).changed() {
                                    bypass_toggled = true;
                                }
                            }
                        });
                });
            });
            ui.add_space(10.0);
        }
        if bypass_toggled {
            self.save();
        }

        Self::card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("BLACKLISTED EXECUTABLES (AUTOMATIC HOOK BYPASS)").size(11.0).strong().color(TEXT_MUTED));
            ui.add_space(8.0);
            ui.add(
                egui::TextEdit::multiline(&mut self.blacklist_buf)
                    .code_editor()
                    .desired_rows(9)
                    .desired_width(f32::INFINITY),
            );
        });

        ui.add_space(12.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
            if self.save_btn(ui, "Save Blacklist") {
                let lines: Vec<String> = self
                    .blacklist_buf
                    .lines()
                    .map(|l| l.trim().to_lowercase())
                    .filter(|l| !l.is_empty())
                    .collect();
                if let Ok(mut c) = self.cfg.write() {
                    c.general.game_blacklist = lines;
                }
                self.save();
            }
        });
    }
}
