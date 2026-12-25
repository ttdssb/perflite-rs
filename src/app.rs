//! Main frameless Windows 11 desktop shell for PerfLite (eframe/egui).
//! Handles font loading, native DWM framing, 14-mode adaptive shell (4 pro minimalist + 4 ultra-minimal + 6 classic),
//! hover-only zero-chrome micro-toolbar, right-click context menu, grouped mode picker,
//! 2x4 theme grid settings popup, shortcuts, feedback toast, system tray, and persistence.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Id,
    Key, Layout, Margin, Order, PointerButton, Pos2, Rect, RichText, Sense, Stroke, StrokeKind,
    Vec2, ViewportCommand, WindowLevel,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use tray_icon::menu::{
    CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem, Submenu,
};
use tray_icon::{
    Icon as TrayIconImg, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
};
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    SetForegroundWindow, ShowWindow, SystemParametersInfoW, SPI_GETWORKAREA, SW_HIDE, SW_SHOW,
};

use crate::config::AppConfig;
use crate::i18n::{self as I, Lang};
use crate::modes::{self, ModeState, UiMode};
use crate::telemetry::{TelemetryEngine, TelemetrySnapshot};
use crate::theme::{self as T, Palette, ThemeId};
use crate::{LaunchArgs, CAT_ICON_PNG};

/// Exact logical width per UI mode across all 14 modes.
pub fn target_width_for(mode: UiMode, hud_horizontal: bool, ribbon_compact: bool) -> f32 {
    match mode {
        UiMode::Dock => 486.0,
        UiMode::Orbital => 848.0,
        UiMode::Drawer => 816.0,
        UiMode::Gauges => 644.0,
        UiMode::Hud => {
            if hud_horizontal {
                724.0
            } else {
                356.0
            }
        }
        UiMode::Island => 438.0,
        UiMode::Ribbon => {
            if ribbon_compact {
                214.0
            } else {
                458.0
            }
        }
        UiMode::Swiss => 312.0,
        UiMode::Rings => 264.0,
        UiMode::Pulse => 336.0,
        UiMode::Spec => 432.0,
        UiMode::Ledger => 700.0,
        UiMode::Rail => 280.0,
        UiMode::Tty => 592.0,
    }
}

#[derive(Clone, Debug)]
enum TrayAction {
    CycleMode,
    SetMode(UiMode),
    SetTheme(ThemeId),
    SetLang(Lang),
    ToggleAutoHideHeader,
    ToggleTopmost,
    ToggleClickThrough,
    TogglePause,
    ToggleVisible,
    ShowAndRaise,
    Quit,
}

struct TrayController {
    tray: TrayIcon,
    cycle_item: MenuItem,
    mode_items: Vec<(UiMode, CheckMenuItem)>,
    theme_submenu: Submenu,
    theme_items: Vec<(ThemeId, CheckMenuItem)>,
    lang_submenu: Submenu,
    lang_zh_item: CheckMenuItem,
    lang_en_item: CheckMenuItem,
    auto_hide_item: CheckMenuItem,
    topmost_item: CheckMenuItem,
    click_through_item: CheckMenuItem,
    pause_item: CheckMenuItem,
    show_hide_item: MenuItem,
    quit_item: MenuItem,
    last_tooltip: String,
}

impl TrayController {
    #[allow(clippy::too_many_arguments)]
    fn create(
        mode: UiMode,
        theme: ThemeId,
        lang: Lang,
        auto_hide_effective: bool,
        topmost: bool,
        queue: Arc<Mutex<Vec<TrayAction>>>,
        egui_ctx: egui::Context,
        visible_flag: Arc<AtomicBool>,
        hwnd_shared: Arc<Mutex<Option<isize>>>,
    ) -> Option<Self> {
        let menu = Menu::new();

        let id_cycle = MenuId::new("cycle");
        let cycle_item = MenuItem::with_id(id_cycle, I::tr(lang, "menu.cycle"), true, None);
        let _ = menu.append(&cycle_item);
        let _ = menu.append(&PredefinedMenuItem::separator());

        // 4 Pro Minimalist modes (K-N), separator, 4 Ultra-Minimal modes (G-J), separator, 6 Classic modes (A-F)
        let mut mode_items = Vec::with_capacity(UiMode::ALL.len());
        for m in UiMode::PRO_MINIMAL {
            let id = MenuId::new(format!("mode:{}", m.as_str()));
            let item = CheckMenuItem::with_id(id, I::tr(lang, m.menu_key()), true, m == mode, None);
            let _ = menu.append(&item);
            mode_items.push((m, item));
        }
        let _ = menu.append(&PredefinedMenuItem::separator());
        for m in UiMode::MINIMAL {
            let id = MenuId::new(format!("mode:{}", m.as_str()));
            let item = CheckMenuItem::with_id(id, I::tr(lang, m.menu_key()), true, m == mode, None);
            let _ = menu.append(&item);
            mode_items.push((m, item));
        }
        let _ = menu.append(&PredefinedMenuItem::separator());
        for m in UiMode::CLASSIC {
            let id = MenuId::new(format!("mode:{}", m.as_str()));
            let item = CheckMenuItem::with_id(id, I::tr(lang, m.menu_key()), true, m == mode, None);
            let _ = menu.append(&item);
            mode_items.push((m, item));
        }
        let _ = menu.append(&PredefinedMenuItem::separator());

        let theme_submenu = Submenu::new(I::tr(lang, "menu.theme"), true);
        let mut theme_items = Vec::with_capacity(ThemeId::ALL.len());
        for tid in ThemeId::ALL {
            let id = MenuId::new(format!("theme:{}", tid.as_str()));
            let item =
                CheckMenuItem::with_id(id, I::tr(lang, tid.i18n_key()), true, tid == theme, None);
            let _ = theme_submenu.append(&item);
            theme_items.push((tid, item));
        }
        let _ = menu.append(&theme_submenu);

        let lang_submenu = Submenu::new(I::tr(lang, "menu.language"), true);
        let lang_zh_item = CheckMenuItem::with_id(
            MenuId::new("lang:zh"),
            I::tr(lang, "menu.lang.zh"),
            true,
            lang == Lang::Zh,
            None,
        );
        let lang_en_item = CheckMenuItem::with_id(
            MenuId::new("lang:en"),
            I::tr(lang, "menu.lang.en"),
            true,
            lang == Lang::En,
            None,
        );
        let _ = lang_submenu.append(&lang_zh_item);
        let _ = lang_submenu.append(&lang_en_item);
        let _ = menu.append(&lang_submenu);

        let auto_hide_item = CheckMenuItem::with_id(
            MenuId::new("auto_hide_header"),
            I::tr(lang, "menu.auto_hide_header"),
            true,
            auto_hide_effective,
            None,
        );
        let topmost_item = CheckMenuItem::with_id(
            MenuId::new("topmost"),
            I::tr(lang, "menu.topmost"),
            true,
            topmost,
            None,
        );
        let click_through_item = CheckMenuItem::with_id(
            MenuId::new("click_through"),
            I::tr(lang, "menu.click_through"),
            true,
            false,
            None,
        );
        let pause_item = CheckMenuItem::with_id(
            MenuId::new("pause"),
            I::tr(lang, "menu.pause"),
            true,
            false,
            None,
        );
        let _ = menu.append(&auto_hide_item);
        let _ = menu.append(&topmost_item);
        let _ = menu.append(&click_through_item);
        let _ = menu.append(&pause_item);
        let _ = menu.append(&PredefinedMenuItem::separator());

        let show_hide_item = MenuItem::with_id(
            MenuId::new("show_hide"),
            I::tr(lang, "menu.show_hide"),
            true,
            None,
        );
        let quit_item =
            MenuItem::with_id(MenuId::new("quit"), I::tr(lang, "menu.quit"), true, None);
        let _ = menu.append(&show_hide_item);
        let _ = menu.append(&quit_item);

        let icon = load_tray_icon()?;
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("PerfLite")
            .with_icon(icon)
            .build()
            .ok()?;

        // Register immediate event handlers so clicks wake the window even while hidden!
        let q_menu = Arc::clone(&queue);
        let ctx_menu = egui_ctx.clone();
        let vis_menu = Arc::clone(&visible_flag);
        let hwnd_menu = Arc::clone(&hwnd_shared);
        MenuEvent::set_event_handler(Some(move |ev: MenuEvent| {
            let id = ev.id.0.as_str();
            let action = match id {
                "cycle" => Some(TrayAction::CycleMode),
                "auto_hide_header" => Some(TrayAction::ToggleAutoHideHeader),
                "topmost" => Some(TrayAction::ToggleTopmost),
                "click_through" => Some(TrayAction::ToggleClickThrough),
                "pause" => Some(TrayAction::TogglePause),
                "show_hide" => Some(TrayAction::ToggleVisible),
                "quit" => Some(TrayAction::Quit),
                "lang:zh" => Some(TrayAction::SetLang(Lang::Zh)),
                "lang:en" => Some(TrayAction::SetLang(Lang::En)),
                _ if id.starts_with("mode:") => {
                    Some(TrayAction::SetMode(UiMode::from_str(&id[5..])))
                }
                _ if id.starts_with("theme:") => {
                    Some(TrayAction::SetTheme(ThemeId::from_str(&id[6..])))
                }
                _ => None,
            };
            if let Some(act) = action {
                let needs_unhide = matches!(
                    act,
                    TrayAction::ShowAndRaise
                        | TrayAction::SetMode(_)
                        | TrayAction::ToggleVisible
                        | TrayAction::Quit
                );
                if let Ok(mut guard) = q_menu.lock() {
                    guard.push(act);
                }
                if needs_unhide && !vis_menu.load(Ordering::Relaxed) {
                    if let Ok(h) = hwnd_menu.lock() {
                        if let Some(hwnd) = *h {
                            unsafe {
                                ShowWindow(hwnd as _, SW_SHOW);
                                SetForegroundWindow(hwnd as _);
                            }
                        }
                    }
                    ctx_menu.send_viewport_cmd(ViewportCommand::Visible(true));
                }
                ctx_menu.request_repaint();
            }
        }));

        let q_tray = queue;
        let ctx_tray = egui_ctx;
        let vis_tray = visible_flag;
        let hwnd_tray = hwnd_shared;
        TrayIconEvent::set_event_handler(Some(move |ev: TrayIconEvent| {
            let activate = matches!(
                ev,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } | TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                }
            );
            if activate {
                if let Ok(mut guard) = q_tray.lock() {
                    guard.push(TrayAction::ShowAndRaise);
                }
                if !vis_tray.load(Ordering::Relaxed) {
                    if let Ok(h) = hwnd_tray.lock() {
                        if let Some(hwnd) = *h {
                            unsafe {
                                ShowWindow(hwnd as _, SW_SHOW);
                                SetForegroundWindow(hwnd as _);
                            }
                        }
                    }
                    ctx_tray.send_viewport_cmd(ViewportCommand::Visible(true));
                }
                ctx_tray.request_repaint();
            }
        }));

        Some(Self {
            tray,
            cycle_item,
            mode_items,
            theme_submenu,
            theme_items,
            lang_submenu,
            lang_zh_item,
            lang_en_item,
            auto_hide_item,
            topmost_item,
            click_through_item,
            pause_item,
            show_hide_item,
            quit_item,
            last_tooltip: String::new(),
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn sync_checks(
        &self,
        mode: UiMode,
        theme: ThemeId,
        lang: Lang,
        auto_hide_effective: bool,
        topmost: bool,
        click_through: bool,
        paused: bool,
    ) {
        for (m, item) in &self.mode_items {
            item.set_checked(*m == mode);
        }
        for (tid, item) in &self.theme_items {
            item.set_checked(*tid == theme);
        }
        self.lang_zh_item.set_checked(lang == Lang::Zh);
        self.lang_en_item.set_checked(lang == Lang::En);
        self.auto_hide_item.set_checked(auto_hide_effective);
        self.topmost_item.set_checked(topmost);
        self.click_through_item.set_checked(click_through);
        self.pause_item.set_checked(paused);
    }

    fn retranslate(&self, lang: Lang) {
        self.cycle_item.set_text(I::tr(lang, "menu.cycle"));
        for (m, item) in &self.mode_items {
            item.set_text(I::tr(lang, m.menu_key()));
        }
        self.theme_submenu.set_text(I::tr(lang, "menu.theme"));
        for (tid, item) in &self.theme_items {
            item.set_text(I::tr(lang, tid.i18n_key()));
        }
        self.lang_submenu.set_text(I::tr(lang, "menu.language"));
        self.lang_zh_item.set_text(I::tr(lang, "menu.lang.zh"));
        self.lang_en_item.set_text(I::tr(lang, "menu.lang.en"));
        self.auto_hide_item
            .set_text(I::tr(lang, "menu.auto_hide_header"));
        self.topmost_item.set_text(I::tr(lang, "menu.topmost"));
        self.click_through_item
            .set_text(I::tr(lang, "menu.click_through"));
        self.pause_item.set_text(I::tr(lang, "menu.pause"));
        self.show_hide_item.set_text(I::tr(lang, "menu.show_hide"));
        self.quit_item.set_text(I::tr(lang, "menu.quit"));
    }

    fn update_tooltip(&mut self, mode: UiMode, lang: Lang, s: &TelemetrySnapshot) {
        let ct = s
            .cpu_temp_c
            .map(|t| format!("{t:.0}°C"))
            .unwrap_or_else(|| "--".to_owned());
        let gt = s
            .dgpu_temp_c
            .map(|t| format!("{t:.0}°C"))
            .unwrap_or_else(|| "--".to_owned());
        let tip = format!(
            "PerfLite ({})\nCPU {:.0}% ({}) | GPU {:.0}% ({})\nRAM {:.1}/{:.1}G | NET ↓{}",
            I::tr(lang, mode.label_key()),
            s.cpu_total,
            ct,
            s.dgpu_util,
            gt,
            s.ram_used_gb,
            s.ram_total_gb,
            T::format_net_rate(s.net_down_bps),
        );
        if tip != self.last_tooltip {
            let _ = self.tray.set_tooltip(Some(&tip));
            self.last_tooltip = tip;
        }
    }
}

fn load_tray_icon() -> Option<TrayIconImg> {
    let img = image::load_from_memory_with_format(CAT_ICON_PNG, image::ImageFormat::Png).ok()?;
    let resized = img.resize_exact(32, 32, image::imageops::FilterType::Lanczos3);
    let rgba = resized.into_rgba8();
    let (w, h) = rgba.dimensions();
    TrayIconImg::from_rgba(rgba.into_raw(), w, h).ok()
}

struct CaptureShot {
    filename: String,
    mode: UiMode,
    theme: ThemeId,
    lang: Lang,
}

struct CaptureDemoState {
    out_dir: PathBuf,
    shots: Vec<CaptureShot>,
    index: usize,
    started_at: Instant,
    step_started_at: Instant,
    settled_frames: u32,
    screenshot_requested: bool,
}

impl CaptureDemoState {
    fn new(out_dir: PathBuf, launch: &LaunchArgs, cfg: &AppConfig) -> Self {
        let _ = fs::create_dir_all(&out_dir);
        let shots = if launch.mode.is_some() || launch.theme.is_some() || launch.lang.is_some() {
            let m = launch.mode.unwrap_or(cfg.mode);
            let t = launch.theme.unwrap_or(cfg.theme);
            let l = launch.lang.unwrap_or(cfg.lang);
            vec![CaptureShot {
                filename: format!("{}_{}_{}.png", m.as_str(), t.as_str(), lang_code(l)),
                mode: m,
                theme: t,
                lang: l,
            }]
        } else {
            vec![
                CaptureShot {
                    filename: "spec_mono_dark_zh.png".into(),
                    mode: UiMode::Spec,
                    theme: ThemeId::MonoDark,
                    lang: Lang::Zh,
                },
                CaptureShot {
                    filename: "spec_paper_light_en.png".into(),
                    mode: UiMode::Spec,
                    theme: ThemeId::PaperLight,
                    lang: Lang::En,
                },
                CaptureShot {
                    filename: "ledger_mono_dark_zh.png".into(),
                    mode: UiMode::Ledger,
                    theme: ThemeId::MonoDark,
                    lang: Lang::Zh,
                },
                CaptureShot {
                    filename: "ledger_macchiato_zh.png".into(),
                    mode: UiMode::Ledger,
                    theme: ThemeId::Macchiato,
                    lang: Lang::Zh,
                },
                CaptureShot {
                    filename: "rail_mono_dark_zh.png".into(),
                    mode: UiMode::Rail,
                    theme: ThemeId::MonoDark,
                    lang: Lang::Zh,
                },
                CaptureShot {
                    filename: "rail_paper_light_zh.png".into(),
                    mode: UiMode::Rail,
                    theme: ThemeId::PaperLight,
                    lang: Lang::Zh,
                },
                CaptureShot {
                    filename: "tty_mono_dark_zh.png".into(),
                    mode: UiMode::Tty,
                    theme: ThemeId::MonoDark,
                    lang: Lang::Zh,
                },
                CaptureShot {
                    filename: "tty_nord_en.png".into(),
                    mode: UiMode::Tty,
                    theme: ThemeId::Nord,
                    lang: Lang::En,
                },
            ]
        };
        let now = Instant::now();
        Self {
            out_dir,
            shots,
            index: 0,
            started_at: now,
            step_started_at: now,
            settled_frames: 0,
            screenshot_requested: false,
        }
    }
}

fn lang_code(l: Lang) -> &'static str {
    match l {
        Lang::Zh => "zh",
        Lang::En => "en",
    }
}

pub struct PerfLiteApp {
    engine: TelemetryEngine,
    mode: UiMode,
    lang: Lang,
    theme: ThemeId,
    palette: Palette,
    alpha: f32,
    topmost: bool,
    interval_ms: u64,
    click_through: bool,
    paused: bool,
    auto_hide_header: Option<bool>,
    mode_state: ModeState,

    // Popups, context menu & feedback toast
    mode_picker_open: bool,
    settings_open: bool,
    context_menu_pos: Option<Pos2>,
    mode_btn_rect: Rect,
    cfg_btn_rect: Rect,
    toast: Option<(String, Instant)>,
    last_wheel_switch: Option<Instant>,

    // Native window & layout tracking
    hwnd: Option<isize>,
    hwnd_shared: Arc<Mutex<Option<isize>>>,
    native_applied: bool,
    visible: bool,
    visible_flag: Arc<AtomicBool>,
    last_sent_size: Vec2,
    last_outer_pos: Option<Pos2>,
    initial_positioned: bool,
    suppress_snap_until: Option<Instant>,
    pending_save_at: Option<Instant>,
    dragging: bool,
    last_anim_tick: Instant,

    // System tray
    tray: Option<TrayController>,
    tray_queue: Arc<Mutex<Vec<TrayAction>>>,

    // Optional automated screenshot capture mode
    capture: Option<CaptureDemoState>,
}

impl PerfLiteApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        cfg: AppConfig,
        launch: LaunchArgs,
    ) -> Self {
        setup_fonts(&cc.egui_ctx);

        let mode = launch.mode.unwrap_or(cfg.mode);
        let lang = launch.lang.unwrap_or(cfg.lang);
        let theme = launch.theme.unwrap_or(cfg.theme);
        let auto_hide_header = launch.auto_hide_header.or(cfg.auto_hide_header);
        let palette = T::palette(theme);
        T::apply_egui_visuals(&cc.egui_ctx, &palette);
        configure_compact_styles(&cc.egui_ctx);

        let mode_state = ModeState {
            dock_mini: cfg.dock_mini,
            drawer_open: cfg.drawer_open,
            hud_horizontal: cfg.hud_horizontal,
            island_expanded: cfg.island_expanded,
            ribbon_compact: launch.ribbon_compact.unwrap_or(cfg.ribbon_compact),
            ribbon_detail: launch.ribbon_detail.unwrap_or(cfg.ribbon_detail),
            pulse_focus: cfg.pulse_focus.min(2),
            sort_by: cfg.sort_by,
            ..Default::default()
        };

        let hwnd = extract_hwnd(cc);
        let hwnd_shared = Arc::new(Mutex::new(hwnd));
        let visible_flag = Arc::new(AtomicBool::new(true));
        let tray_queue = Arc::new(Mutex::new(Vec::new()));

        let auto_hide_effective = auto_hide_header.unwrap_or_else(|| mode.is_minimal());
        let tray = if launch.capture_demo.is_none() {
            TrayController::create(
                mode,
                theme,
                lang,
                auto_hide_effective,
                cfg.topmost,
                Arc::clone(&tray_queue),
                cc.egui_ctx.clone(),
                Arc::clone(&visible_flag),
                Arc::clone(&hwnd_shared),
            )
        } else {
            None
        };

        let ctx_for_tick = cc.egui_ctx.clone();
        let engine = TelemetryEngine::start(
            cfg.interval_ms,
            Some(Box::new(move || {
                ctx_for_tick.request_repaint();
            })),
        );

        let capture = launch
            .capture_demo
            .as_ref()
            .map(|dir| CaptureDemoState::new(dir.clone(), &launch, &cfg));

        let initial_w = target_width_for(mode, mode_state.hud_horizontal, mode_state.ribbon_compact);
        let initial_pos = match (cfg.x, cfg.y) {
            (Some(x), Some(y)) => Some(Pos2::new(x, y)),
            _ => None,
        };

        let mut app = Self {
            engine,
            mode,
            lang,
            theme,
            palette,
            alpha: cfg.alpha,
            topmost: cfg.topmost,
            interval_ms: cfg.interval_ms,
            click_through: false,
            paused: false,
            auto_hide_header,
            mode_state,
            mode_picker_open: false,
            settings_open: false,
            context_menu_pos: None,
            mode_btn_rect: Rect::NOTHING,
            cfg_btn_rect: Rect::NOTHING,
            toast: None,
            last_wheel_switch: None,
            hwnd,
            hwnd_shared,
            native_applied: false,
            visible: true,
            visible_flag,
            last_sent_size: Vec2::new(initial_w, 0.0),
            last_outer_pos: initial_pos,
            initial_positioned: false,
            suppress_snap_until: None,
            pending_save_at: None,
            dragging: false,
            last_anim_tick: Instant::now(),
            tray,
            tray_queue,
            capture,
        };

        if let Some(cap) = &app.capture {
            app.mode_state.dock_mini = false;
            app.mode_state.drawer_open = true;
            app.mode_state.hud_horizontal = false;
            app.mode_state.island_expanded = true;
            app.mode_state.ribbon_compact = launch.ribbon_compact.unwrap_or(false);
            app.mode_state.ribbon_detail = launch.ribbon_detail.unwrap_or(false);
            app.mode_state.pulse_focus = 0;
            app.auto_hide_header = launch.auto_hide_header;
            app.initial_positioned = false;
            if let Some(first) = cap.shots.first() {
                app.mode = first.mode;
                app.theme = first.theme;
                app.lang = first.lang;
                app.palette = T::palette(app.theme);
                T::apply_egui_visuals(&cc.egui_ctx, &app.palette);
            }
        }

        if app.hwnd.is_some() {
            app.apply_native_effects();
            app.native_applied = true;
        }

        app
    }

    #[inline]
    fn effective_auto_hide(&self) -> bool {
        self.auto_hide_header
            .unwrap_or_else(|| self.mode.is_minimal())
    }

    fn build_config(&self) -> AppConfig {
        AppConfig {
            mode: self.mode,
            lang: self.lang,
            theme: self.theme,
            alpha: self.alpha,
            topmost: self.topmost,
            interval_ms: self.interval_ms,
            sort_by: self.mode_state.sort_by,
            dock_mini: self.mode_state.dock_mini,
            drawer_open: self.mode_state.drawer_open,
            hud_horizontal: self.mode_state.hud_horizontal,
            island_expanded: self.mode_state.island_expanded,
            ribbon_compact: self.mode_state.ribbon_compact,
            ribbon_detail: self.mode_state.ribbon_detail,
            pulse_focus: self.mode_state.pulse_focus.min(2),
            auto_hide_header: self.auto_hide_header,
            x: self.last_outer_pos.map(|p| p.x),
            y: self.last_outer_pos.map(|p| p.y),
        }
    }

    fn save_config_now(&mut self) {
        if self.capture.is_some() {
            return;
        }
        self.pending_save_at = None;
        self.build_config().save();
    }

    fn schedule_config_save(&mut self) {
        if self.capture.is_some() {
            return;
        }
        self.pending_save_at = Some(Instant::now() + Duration::from_millis(400));
    }

    fn show_toast(&mut self, ctx: &egui::Context, msg: impl Into<String>) {
        if self.capture.is_some() {
            return;
        }
        self.toast = Some((msg.into(), Instant::now() + Duration::from_millis(1150)));
        ctx.request_repaint();
    }

    fn border_rgb_for_mode(&self) -> [u8; 3] {
        let p = &self.palette;
        let c = if self.mode.is_minimal()
            || matches!(self.theme, ThemeId::MonoDark | ThemeId::PaperLight)
        {
            p.surface2
        } else {
            match self.mode {
                UiMode::Dock => p.mauve,
                UiMode::Orbital => p.blue,
                UiMode::Drawer => p.mauve,
                UiMode::Gauges => p.teal,
                UiMode::Hud => p.pink,
                UiMode::Island => p.pink,
                _ => p.surface2,
            }
        };
        [c.r(), c.g(), c.b()]
    }

    fn apply_native_effects(&self) {
        if let Some(hwnd) = self.hwnd {
            crate::win_native::apply_win11_native_frame(
                hwnd,
                self.border_rgb_for_mode(),
                self.palette.is_dark,
            );
            crate::win_native::set_window_topmost(hwnd, self.topmost);
            crate::win_native::set_window_opacity(hwnd, self.alpha);
            if self.click_through {
                crate::win_native::set_click_through(hwnd, true);
            }
        }
    }

    fn sync_tray_state(&self) {
        if let Some(tray) = &self.tray {
            tray.sync_checks(
                self.mode,
                self.theme,
                self.lang,
                self.effective_auto_hide(),
                self.topmost,
                self.click_through,
                self.paused,
            );
        }
    }

    fn set_mode(&mut self, ctx: &egui::Context, new_mode: UiMode) {
        self.mode = new_mode;
        self.mode_picker_open = false;
        self.context_menu_pos = None;
        self.apply_native_effects();
        self.sync_tray_state();
        self.save_config_now();
        ctx.request_repaint();
    }

    fn cycle_mode(&mut self, ctx: &egui::Context) {
        self.set_mode(ctx, self.mode.next());
    }

    fn prev_mode(&mut self, ctx: &egui::Context) {
        self.set_mode(ctx, self.mode.prev());
    }

    fn set_theme(&mut self, ctx: &egui::Context, new_theme: ThemeId, notify: bool) {
        self.theme = new_theme;
        self.palette = T::palette(new_theme);
        T::apply_egui_visuals(ctx, &self.palette);
        configure_compact_styles(ctx);
        self.apply_native_effects();
        self.sync_tray_state();
        self.save_config_now();
        if notify {
            self.show_toast(ctx, I::tr(self.lang, new_theme.i18n_key()));
        }
        ctx.request_repaint();
    }

    fn cycle_theme(&mut self, ctx: &egui::Context, forward: bool) {
        let next = if forward {
            self.theme.next()
        } else {
            self.theme.prev()
        };
        self.set_theme(ctx, next, true);
    }

    fn set_language(&mut self, ctx: &egui::Context, new_lang: Lang) {
        self.lang = new_lang;
        if let Some(tray) = &self.tray {
            tray.retranslate(new_lang);
        }
        self.sync_tray_state();
        self.save_config_now();
        ctx.request_repaint();
    }

    fn toggle_language(&mut self, ctx: &egui::Context) {
        self.set_language(ctx, self.lang.toggle());
    }

    fn toggle_auto_hide_header(&mut self, ctx: &egui::Context) {
        let next = !self.effective_auto_hide();
        self.auto_hide_header = Some(next);
        self.sync_tray_state();
        self.save_config_now();
        let key = if next {
            "toast.header_auto"
        } else {
            "toast.header_pinned"
        };
        self.show_toast(ctx, I::tr(self.lang, key));
    }

    fn toggle_topmost(&mut self, ctx: &egui::Context) {
        self.topmost = !self.topmost;
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if self.topmost {
            WindowLevel::AlwaysOnTop
        } else {
            WindowLevel::Normal
        }));
        if let Some(hwnd) = self.hwnd {
            crate::win_native::set_window_topmost(hwnd, self.topmost);
        }
        self.sync_tray_state();
        self.save_config_now();
        let key = if self.topmost {
            "toast.topmost_on"
        } else {
            "toast.topmost_off"
        };
        self.show_toast(ctx, I::tr(self.lang, key));
    }

    fn toggle_click_through(&mut self, ctx: &egui::Context) {
        self.click_through = !self.click_through;
        if let Some(hwnd) = self.hwnd {
            crate::win_native::set_click_through(hwnd, self.click_through);
            if !self.click_through {
                crate::win_native::set_window_opacity(hwnd, self.alpha);
            }
        }
        self.sync_tray_state();
        let key = if self.click_through {
            "toast.click_through_on"
        } else {
            "toast.click_through_off"
        };
        self.show_toast(ctx, I::tr(self.lang, key));
    }

    fn toggle_pause(&mut self, ctx: &egui::Context) {
        self.paused = !self.paused;
        self.engine.set_paused(self.paused);
        self.sync_tray_state();
        let key = if self.paused {
            "toast.paused"
        } else {
            "toast.resumed"
        };
        self.show_toast(ctx, I::tr(self.lang, key));
    }

    fn set_interval_ms(&mut self, ms: u64) {
        self.interval_ms = ms;
        self.engine.set_interval_ms(ms);
        self.save_config_now();
    }

    fn set_alpha(&mut self, alpha: f32) {
        self.alpha = (alpha.clamp(0.65, 1.0) * 100.0).round() / 100.0;
        if let Some(hwnd) = self.hwnd {
            crate::win_native::set_window_opacity(hwnd, self.alpha);
            if self.click_through {
                crate::win_native::set_click_through(hwnd, true);
            }
        }
        self.schedule_config_save();
    }

    fn toggle_full_opaque(&mut self) {
        let next = if self.alpha >= 0.995 { 0.90 } else { 1.0 };
        self.set_alpha(next);
        self.save_config_now();
    }

    fn toggle_collapse_current(&mut self, ctx: &egui::Context) {
        match self.mode {
            UiMode::Dock => {
                self.mode_state.dock_mini = !self.mode_state.dock_mini;
            }
            UiMode::Drawer => {
                self.mode_state.drawer_open = !self.mode_state.drawer_open;
            }
            UiMode::Hud => {
                self.mode_state.hud_horizontal = !self.mode_state.hud_horizontal;
            }
            UiMode::Island => {
                self.mode_state.island_expanded = !self.mode_state.island_expanded;
            }
            UiMode::Ribbon => {
                self.mode_state.ribbon_compact = !self.mode_state.ribbon_compact;
            }
            _ => return,
        }
        self.save_config_now();
        ctx.request_repaint();
    }

    fn handle_mode_wheel(&mut self, ctx: &egui::Context, hovered: bool) {
        if !hovered {
            return;
        }
        let scroll_y = ctx.input(|i| i.raw_scroll_delta.y);
        if scroll_y.abs() < 1.0 {
            return;
        }
        let now = Instant::now();
        if self
            .last_wheel_switch
            .is_some_and(|t| now.duration_since(t) < Duration::from_millis(120))
        {
            return;
        }
        self.last_wheel_switch = Some(now);
        if scroll_y > 0.0 {
            self.prev_mode(ctx);
        } else {
            self.cycle_mode(ctx);
        }
    }

    fn hide_to_tray(&mut self, ctx: &egui::Context) {
        self.mode_picker_open = false;
        self.settings_open = false;
        self.context_menu_pos = None;
        self.visible = false;
        self.visible_flag.store(false, Ordering::Relaxed);
        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        if let Some(hwnd) = self.hwnd {
            unsafe {
                ShowWindow(hwnd as _, SW_HIDE);
            }
        }
    }

    fn show_and_raise(&mut self, ctx: &egui::Context) {
        self.visible = true;
        self.visible_flag.store(true, Ordering::Relaxed);
        if let Some(hwnd) = self.hwnd {
            unsafe {
                ShowWindow(hwnd as _, SW_SHOW);
                SetForegroundWindow(hwnd as _);
            }
        }
        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(ViewportCommand::Focus);
        self.apply_native_effects();
        ctx.request_repaint();
    }

    fn quit_app(&mut self, ctx: &egui::Context) {
        self.save_config_now();
        self.engine.stop();
        self.tray = None;
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }

    fn work_area_logical(&self, ctx: &egui::Context) -> Option<Rect> {
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        let ok = unsafe {
            SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut rect as *mut RECT as *mut _, 0)
        };
        if ok != 0 {
            let ppp = ctx.pixels_per_point().max(0.5);
            return Some(Rect::from_min_max(
                Pos2::new(rect.left as f32 / ppp, rect.top as f32 / ppp),
                Pos2::new(rect.right as f32 / ppp, rect.bottom as f32 / ppp),
            ));
        }
        ctx.input(|i| i.viewport().monitor_size)
            .map(|sz| Rect::from_min_size(Pos2::ZERO, sz))
    }

    fn current_outer_pos(&self, ctx: &egui::Context) -> Option<Pos2> {
        if self
            .suppress_snap_until
            .is_some_and(|t| Instant::now() < t)
        {
            return self.last_outer_pos;
        }
        ctx.input(|i| i.viewport().outer_rect)
            .map(|r| r.min)
            .or(self.last_outer_pos)
    }

    fn reset_position(&mut self, ctx: &egui::Context) {
        let w = target_width_for(
            self.mode,
            self.mode_state.hud_horizontal,
            self.mode_state.ribbon_compact,
        );
        if let Some(wa) = self.work_area_logical(ctx) {
            let (nx, ny) = if self.capture.is_some() {
                ((wa.left() + 64.0).min((wa.right() - w).max(wa.left())), wa.top() + 48.0)
            } else {
                ((wa.right() - w - 18.0).max(wa.left()), (wa.top() + 28.0).max(wa.top()))
            };
            let pos = Pos2::new(nx, ny);
            self.last_outer_pos = Some(pos);
            self.suppress_snap_until = Some(Instant::now() + Duration::from_millis(220));
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos));
            self.save_config_now();
        }
    }

    fn anchor_adjust_x(&mut self, ctx: &egui::Context, prev_pos: Pos2, prev_w: f32, new_w: f32) {
        let Some(wa) = self.work_area_logical(ctx) else {
            return;
        };
        let prev_center_x = prev_pos.x + prev_w * 0.5;
        let prev_right = prev_pos.x + prev_w;
        let nx = if (prev_center_x - wa.center().x).abs() < 120.0 {
            // Preserve top-center alignment (ideal for Zen Ribbon)
            prev_center_x - new_w * 0.5
        } else if prev_right > wa.center().x + 60.0 {
            // Preserve right edge alignment
            prev_right - new_w
        } else {
            // Preserve left edge alignment
            prev_pos.x
        };
        let nx = nx.clamp(wa.left(), (wa.right() - new_w).max(wa.left()));
        let ny = prev_pos.y.clamp(wa.top(), (wa.bottom() - 40.0).max(wa.top()));
        let new_pos = Pos2::new(nx, ny);
        self.last_outer_pos = Some(new_pos);
        self.suppress_snap_until = Some(Instant::now() + Duration::from_millis(220));
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(new_pos));
    }

    fn snap_position_if_moved(&mut self, ctx: &egui::Context) {
        if !self.initial_positioned
            || self
                .suppress_snap_until
                .is_some_and(|t| Instant::now() < t)
        {
            return;
        }
        let Some(outer) = ctx.input(|i| i.viewport().outer_rect) else {
            return;
        };
        let pos = outer.min;
        if let Some(prev) = self.last_outer_pos {
            if (pos.x - prev.x).abs() > 1.0 || (pos.y - prev.y).abs() > 1.0 {
                let mut snapped = pos;
                if let Some(wa) = self.work_area_logical(ctx) {
                    let snap = 16.0;
                    let win_center_x = snapped.x + outer.width() * 0.5;
                    if (snapped.x - wa.left()).abs() < snap {
                        snapped.x = wa.left();
                    } else if ((snapped.x + outer.width()) - wa.right()).abs() < snap {
                        snapped.x = wa.right() - outer.width();
                    } else if (win_center_x - wa.center().x).abs() < snap {
                        snapped.x = wa.center().x - outer.width() * 0.5;
                    }
                    if (snapped.y - wa.top()).abs() < snap {
                        snapped.y = wa.top();
                    } else if ((snapped.y + outer.height()) - wa.bottom()).abs() < snap {
                        snapped.y = wa.bottom() - outer.height();
                    }
                }
                if (snapped.x - pos.x).abs() > 0.5 || (snapped.y - pos.y).abs() > 0.5 {
                    ctx.send_viewport_cmd(ViewportCommand::OuterPosition(snapped));
                }
                self.last_outer_pos = Some(snapped);
                self.schedule_config_save();
            }
        } else {
            self.last_outer_pos = Some(pos);
        }
    }

    fn process_tray_events(&mut self, ctx: &egui::Context) {
        let actions: Vec<TrayAction> = {
            let Ok(mut guard) = self.tray_queue.lock() else {
                return;
            };
            if guard.is_empty() {
                return;
            }
            std::mem::take(&mut *guard)
        };

        for act in actions {
            match act {
                TrayAction::CycleMode => self.cycle_mode(ctx),
                TrayAction::SetMode(m) => {
                    self.show_and_raise(ctx);
                    self.set_mode(ctx, m);
                }
                TrayAction::SetTheme(t) => self.set_theme(ctx, t, true),
                TrayAction::SetLang(l) => self.set_language(ctx, l),
                TrayAction::ToggleAutoHideHeader => self.toggle_auto_hide_header(ctx),
                TrayAction::ToggleTopmost => self.toggle_topmost(ctx),
                TrayAction::ToggleClickThrough => self.toggle_click_through(ctx),
                TrayAction::TogglePause => self.toggle_pause(ctx),
                TrayAction::ToggleVisible => {
                    if self.visible {
                        self.hide_to_tray(ctx);
                    } else {
                        self.show_and_raise(ctx);
                    }
                }
                TrayAction::ShowAndRaise => self.show_and_raise(ctx),
                TrayAction::Quit => self.quit_app(ctx),
            }
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if self.capture.is_some() {
            return;
        }
        let mut step_mode: i8 = 0; // -1 prev, +1 next
        let mut digit_mode: Option<UiMode> = None;
        let mut theme_dir: i8 = 0; // -1 prev, +1 next
        let mut key_h = false;
        let mut key_l = false;
        let mut key_m = false;
        let mut key_t = false;
        let mut key_space = false;
        let mut key_esc = false;

        ctx.input(|i| {
            if i.key_pressed(Key::Tab) {
                step_mode = if i.modifiers.shift { -1 } else { 1 };
            }
            if !i.modifiers.ctrl && !i.modifiers.alt {
                if i.key_pressed(Key::CloseBracket) {
                    step_mode = 1;
                } else if i.key_pressed(Key::OpenBracket) {
                    step_mode = -1;
                } else if i.key_pressed(Key::Num1) {
                    digit_mode = Some(UiMode::Dock);
                } else if i.key_pressed(Key::Num2) {
                    digit_mode = Some(UiMode::Orbital);
                } else if i.key_pressed(Key::Num3) {
                    digit_mode = Some(UiMode::Drawer);
                } else if i.key_pressed(Key::Num4) {
                    digit_mode = Some(UiMode::Gauges);
                } else if i.key_pressed(Key::Num5) {
                    digit_mode = Some(UiMode::Hud);
                } else if i.key_pressed(Key::Num6) {
                    digit_mode = Some(UiMode::Island);
                } else if i.key_pressed(Key::Num7) {
                    digit_mode = Some(UiMode::Ribbon);
                } else if i.key_pressed(Key::Num8) {
                    digit_mode = Some(UiMode::Swiss);
                } else if i.key_pressed(Key::Num9) {
                    digit_mode = Some(UiMode::Rings);
                } else if i.key_pressed(Key::Num0) {
                    digit_mode = Some(UiMode::Pulse);
                } else if i.key_pressed(Key::F1) {
                    digit_mode = Some(UiMode::Spec);
                } else if i.key_pressed(Key::F2) {
                    digit_mode = Some(UiMode::Ledger);
                } else if i.key_pressed(Key::F3) {
                    digit_mode = Some(UiMode::Rail);
                } else if i.key_pressed(Key::F4) {
                    digit_mode = Some(UiMode::Tty);
                } else if i.key_pressed(Key::K) {
                    theme_dir = if i.modifiers.shift { -1 } else { 1 };
                } else if i.key_pressed(Key::H) {
                    key_h = true;
                } else if i.key_pressed(Key::L) {
                    key_l = true;
                } else if i.key_pressed(Key::M) {
                    key_m = true;
                } else if i.key_pressed(Key::T) {
                    key_t = true;
                } else if i.key_pressed(Key::Space) {
                    key_space = true;
                }
            }
            if i.key_pressed(Key::Escape) {
                key_esc = true;
            }
        });

        if step_mode > 0 {
            self.cycle_mode(ctx);
        } else if step_mode < 0 {
            self.prev_mode(ctx);
        }
        if let Some(m) = digit_mode {
            self.set_mode(ctx, m);
        }
        if theme_dir != 0 {
            self.cycle_theme(ctx, theme_dir > 0);
        }
        if key_h {
            self.toggle_auto_hide_header(ctx);
        }
        if key_l {
            self.toggle_language(ctx);
        }
        if key_m {
            self.toggle_collapse_current(ctx);
        }
        if key_t {
            self.toggle_topmost(ctx);
        }
        if key_space {
            self.toggle_pause(ctx);
        }
        if key_esc {
            if self.context_menu_pos.is_some() || self.mode_picker_open || self.settings_open {
                self.context_menu_pos = None;
                self.mode_picker_open = false;
                self.settings_open = false;
            } else {
                self.hide_to_tray(ctx);
            }
        }
    }

    /// Sleek floating hover micro-toolbar (Zero-Chrome Minimalist UX, height 22px, zero layout shift).
    fn render_hover_micro_toolbar(&mut self, ctx: &egui::Context) {
        let p = self.palette;
        let lang = self.lang;

        egui::Area::new(Id::new("perflite_hover_micro_toolbar"))
            .order(Order::Foreground)
            .anchor(Align2::RIGHT_TOP, Vec2::new(-4.0, 4.0))
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(T::with_alpha(p.mantle, 236))
                    .stroke(Stroke::new(1.0_f32, p.surface2))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(Margin::symmetric(4, 2))
                    .show(ui, |ui| {
                        ui.set_height(18.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;

                            if micro_bar_btn(ui, "‹", false, false, &p)
                                .on_hover_text(I::tr(lang, "tip.prev_mode"))
                                .clicked()
                            {
                                self.prev_mode(ctx);
                            }

                            let mode_lbl = format!("{} ▾", self.mode.short_label());
                            let mode_btn = ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(mode_lbl).color(p.text).strong().size(10.0),
                                    )
                                    .fill(if self.mode_picker_open {
                                        T::with_alpha(p.pink, 42)
                                    } else {
                                        T::with_alpha(p.surface0, 185)
                                    })
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        if self.mode_picker_open {
                                            p.pink
                                        } else {
                                            T::with_alpha(p.surface2, 160)
                                        },
                                    ))
                                    .corner_radius(CornerRadius::same(4))
                                    .min_size(Vec2::new(30.0, 18.0)),
                                )
                                .on_hover_text(I::tr(lang, "tip.mode_menu"));
                            self.mode_btn_rect = mode_btn.rect;
                            self.handle_mode_wheel(ctx, mode_btn.hovered());
                            if mode_btn.clicked() {
                                self.mode_picker_open = !self.mode_picker_open;
                                self.settings_open = false;
                                self.context_menu_pos = None;
                            }

                            if micro_bar_btn(ui, "›", false, false, &p)
                                .on_hover_text(I::tr(lang, "tip.next_mode"))
                                .clicked()
                            {
                                self.cycle_mode(ctx);
                            }

                            let cfg_btn = micro_bar_btn(ui, "⚙", self.settings_open, false, &p)
                                .on_hover_text(I::tr(lang, "tip.settings"));
                            self.cfg_btn_rect = cfg_btn.rect;
                            if cfg_btn.clicked() {
                                self.settings_open = !self.settings_open;
                                self.mode_picker_open = false;
                                self.context_menu_pos = None;
                            }

                            if micro_bar_btn(ui, "—", false, false, &p)
                                .on_hover_text(I::tr(lang, "tip.hide"))
                                .clicked()
                            {
                                self.hide_to_tray(ctx);
                            }

                            if micro_bar_btn(ui, "×", false, true, &p)
                                .on_hover_text(I::tr(lang, "tip.close"))
                                .clicked()
                            {
                                self.quit_app(ctx);
                            }
                        });
                    });
            });
    }

    /// Streamlined Classic Titlebar with unified `[‹] [Mode Label ▾] [›]` switcher + wheel scroll.
    fn render_titlebar(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        snap: &TelemetrySnapshot,
        target_w: f32,
    ) {
        let p = self.palette;
        let lang = self.lang;
        let is_wide = target_w >= 540.0;
        let is_narrow = target_w < 340.0;
        let is_micro = target_w < 280.0;

        let bar_h = 30.0;
        let (bar_rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), bar_h), Sense::hover());

        // Interactive drag background registered BEFORE buttons so buttons take priority
        let drag_resp = ui.interact(
            bar_rect,
            Id::new("perflite_titlebar_drag"),
            Sense::click_and_drag(),
        );
        if drag_resp.drag_started_by(PointerButton::Primary) {
            self.dragging = true;
            self.engine.set_drag_paused(true);
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if drag_resp.double_clicked() {
            self.toggle_collapse_current(ctx);
        }

        let inner_rect = bar_rect.shrink2(Vec2::new(if is_micro { 4.0 } else { 8.0 }, 2.0));
        let mut bar_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(inner_rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        bar_ui.spacing_mut().item_spacing.x = if is_narrow { 3.0 } else { 5.0 };

        // Left: reactive cat + PerfLite title (wide or paused) + battery pill
        if !is_micro {
            let cat = if snap.cpu_temp_c.is_some_and(|t| t >= 84.0) {
                "(=x_x=)"
            } else if snap.cpu_total >= 65.0 {
                "(=•̀ω•́=)"
            } else {
                "(=^･ω･^=)"
            };
            let cat_resp = bar_ui.label(RichText::new(cat).color(p.pink).strong().size(11.5));
            if cat_resp.hovered() {
                let mut hw_tip = snap.cpu_name.clone();
                if snap.dgpu_available && !snap.dgpu_name.is_empty() {
                    hw_tip.push('\n');
                    hw_tip.push_str(&snap.dgpu_name);
                }
                if !hw_tip.is_empty() {
                    cat_resp.on_hover_text(hw_tip);
                }
            }

            if is_wide || (self.paused && !is_narrow) {
                let title = if self.paused {
                    I::tr(lang, "title.paused")
                } else {
                    "PerfLite"
                };
                bar_ui.label(RichText::new(title).color(p.text).strong().size(11.5));
            }

            if target_w >= 410.0 && snap.battery.present {
                let bat_icon = if snap.battery.ac_online { "⚡" } else { "🔋" };
                let bat_txt = format!("{}{:.0}%", bat_icon, snap.battery.percent);
                let bat_resp = egui::Frame::new()
                    .fill(T::with_alpha(p.green, 36))
                    .stroke(Stroke::new(1.0_f32, T::with_alpha(p.green, 90)))
                    .corner_radius(CornerRadius::same(7))
                    .inner_margin(Margin::symmetric(5, 1))
                    .show(&mut bar_ui, |ui| {
                        ui.label(RichText::new(bat_txt).color(p.green).size(10.5))
                    });
                let status = if snap.battery.charging {
                    match lang {
                        Lang::Zh => format!("充电中 ({:.1}W)", snap.battery.rate_w.abs()),
                        Lang::En => format!("Charging ({:.1}W)", snap.battery.rate_w.abs()),
                    }
                } else if snap.battery.discharging {
                    match lang {
                        Lang::Zh => format!("放电中 ({:.1}W)", snap.battery.rate_w.abs()),
                        Lang::En => format!("Discharging ({:.1}W)", snap.battery.rate_w.abs()),
                    }
                } else {
                    I::tr(lang, "drw.g.ac").to_owned()
                };
                bat_resp.inner.on_hover_text(status);
            }
        }

        // Right-aligned unified controls
        bar_ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = if is_micro { 2.5 } else { 4.0 };

            // × Close
            if title_icon_btn(ui, "×", false, true, &p)
                .on_hover_text(I::tr(lang, "tip.close"))
                .clicked()
            {
                self.quit_app(ctx);
            }

            // — Hide to Tray
            if title_icon_btn(ui, "—", false, false, &p)
                .on_hover_text(I::tr(lang, "tip.hide"))
                .clicked()
            {
                self.hide_to_tray(ctx);
            }

            // ⚙ Settings popup
            let cfg_btn = title_icon_btn(ui, "⚙", self.settings_open, false, &p)
                .on_hover_text(I::tr(lang, "tip.settings"));
            self.cfg_btn_rect = cfg_btn.rect;
            if cfg_btn.clicked() {
                self.settings_open = !self.settings_open;
                self.mode_picker_open = false;
                self.context_menu_pos = None;
            }

            // 📌 Pin / Topmost
            if title_icon_btn(ui, "📌", self.topmost, false, &p)
                .on_hover_text(I::tr(lang, "tip.pin"))
                .clicked()
            {
                self.toggle_topmost(ctx);
            }

            // EN / 中 1-click language toggle
            if pill_btn(
                ui,
                I::tr(lang, "btn.lang"),
                T::with_alpha(p.teal, 42),
                p.teal,
                T::with_alpha(p.teal, 118),
                10.5,
            )
            .on_hover_text(I::tr(lang, "tip.lang"))
            .clicked()
            {
                self.toggle_language(ctx);
            }

            // Mode A Mini / Full quick toggle
            if self.mode == UiMode::Dock {
                let lbl = if self.mode_state.dock_mini {
                    I::tr(lang, "btn.expand")
                } else {
                    I::tr(lang, "btn.mini")
                };
                if pill_btn(
                    ui,
                    lbl,
                    T::with_alpha(p.surface0, 205),
                    p.pink,
                    T::with_alpha(p.pink, 105),
                    10.5,
                )
                .on_hover_text(I::tr(lang, "tip.mini"))
                .clicked()
                {
                    self.mode_state.dock_mini = !self.mode_state.dock_mini;
                    self.save_config_now();
                    ctx.request_repaint();
                }
            } else if self.mode == UiMode::Ribbon && !is_micro {
                let lbl = if self.mode_state.ribbon_compact {
                    I::tr(lang, "btn.expand")
                } else {
                    match lang {
                        Lang::Zh => "微标",
                        Lang::En => "Nano",
                    }
                };
                if pill_btn(
                    ui,
                    lbl,
                    T::with_alpha(p.surface0, 205),
                    p.pink,
                    T::with_alpha(p.pink, 105),
                    10.5,
                )
                .on_hover_text(I::tr(lang, "ribbon.nano_tip"))
                .clicked()
                {
                    self.toggle_collapse_current(ctx);
                }
            }

            // Unified crisp mode switcher: [‹] [Mode Label ▾] [›] (reversed order in right_to_left)
            if pill_btn(
                ui,
                "›",
                T::with_alpha(p.surface0, 180),
                p.subtext1,
                T::with_alpha(p.surface2, 130),
                11.5,
            )
            .on_hover_text(I::tr(lang, "tip.next_mode"))
            .clicked()
            {
                self.cycle_mode(ctx);
            }

            let mode_txt = if is_narrow {
                format!("{} ▾", self.mode.short_label())
            } else {
                format!("{} ▾", I::tr(lang, self.mode.label_key()))
            };
            let picker = pill_btn(
                ui,
                &mode_txt,
                T::with_alpha(p.pink, 46),
                p.pink,
                T::with_alpha(p.pink, 155),
                10.5,
            )
            .on_hover_text(I::tr(lang, "tip.mode_menu"));
            self.mode_btn_rect = picker.rect;
            self.handle_mode_wheel(ctx, picker.hovered());
            if picker.clicked() {
                self.mode_picker_open = !self.mode_picker_open;
                self.settings_open = false;
                self.context_menu_pos = None;
            }

            if pill_btn(
                ui,
                "‹",
                T::with_alpha(p.surface0, 180),
                p.subtext1,
                T::with_alpha(p.surface2, 130),
                11.5,
            )
            .on_hover_text(I::tr(lang, "tip.prev_mode"))
            .clicked()
            {
                self.prev_mode(ctx);
            }
        });
    }

    /// Grouped 3-section Mode Picker popup (Pro Minimal 2x2 + Ultra-Minimal 2x2 + Full Dashboards 2x3).
    fn render_mode_picker_popup(&mut self, ctx: &egui::Context) {
        if !self.mode_picker_open {
            return;
        }
        let p = self.palette;
        let lang = self.lang;
        let screen = ctx.screen_rect();
        const FRAME_PAD: f32 = 16.0;
        let popup_w = (screen.width() - FRAME_PAD - 8.0).clamp(198.0, 252.0);
        let outer_w = popup_w + FRAME_PAD;
        let x = (self.mode_btn_rect.center().x - outer_w * 0.5)
            .min(screen.width() - outer_w - 4.0)
            .max(4.0);
        let y = (self.mode_btn_rect.bottom() + 4.0)
            .clamp(26.0, (screen.height() - 292.0).max(26.0));

        let mut picked: Option<UiMode> = None;

        let area_resp = egui::Area::new(Id::new("perflite_mode_picker_popup"))
            .order(Order::Foreground)
            .fixed_pos(Pos2::new(x, y))
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(p.mantle)
                    .stroke(Stroke::new(1.0_f32, p.surface2))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(7))
                    .show(ui, |ui| {
                        ui.set_width(popup_w);
                        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);

                        let col_gap = 4.0;
                        let card_w = (popup_w - col_gap) * 0.5;

                        // Section 1: Pro Minimal · Dense (F1-F4) — 2x2 grid
                        ui.label(
                            RichText::new(I::tr(lang, "mode.group.pro_minimal"))
                                .color(p.subtext0)
                                .size(10.0),
                        );
                        let pro_hints = ["F1", "F2", "F3", "F4"];
                        for row_idx in 0..2 {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = col_gap;
                                for col_idx in 0..2 {
                                    let idx = row_idx * 2 + col_idx;
                                    let m = UiMode::PRO_MINIMAL[idx];
                                    if mode_grid_card(
                                        ui,
                                        Vec2::new(card_w, 25.0),
                                        I::tr(lang, m.label_key()),
                                        pro_hints[idx],
                                        m == self.mode,
                                        &p,
                                    )
                                    .on_hover_text(I::tr(lang, m.menu_key()))
                                    .clicked()
                                    {
                                        picked = Some(m);
                                    }
                                }
                            });
                        }

                        // Subtle divider
                        let (div1_r, _) =
                            ui.allocate_exact_size(Vec2::new(popup_w, 5.0), Sense::hover());
                        ui.painter().line_segment(
                            [
                                Pos2::new(div1_r.left(), div1_r.center().y),
                                Pos2::new(div1_r.right(), div1_r.center().y),
                            ],
                            Stroke::new(1.0_f32, T::with_alpha(p.surface1, 180)),
                        );

                        // Section 2: Ultra-Minimal (7-0) — 2x2 grid
                        ui.label(
                            RichText::new(I::tr(lang, "mode.group.minimal"))
                                .color(p.subtext0)
                                .size(10.0),
                        );
                        let min_hints = ["7", "8", "9", "0"];
                        for row_idx in 0..2 {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = col_gap;
                                for col_idx in 0..2 {
                                    let idx = row_idx * 2 + col_idx;
                                    let m = UiMode::MINIMAL[idx];
                                    if mode_grid_card(
                                        ui,
                                        Vec2::new(card_w, 25.0),
                                        I::tr(lang, m.label_key()),
                                        min_hints[idx],
                                        m == self.mode,
                                        &p,
                                    )
                                    .on_hover_text(I::tr(lang, m.menu_key()))
                                    .clicked()
                                    {
                                        picked = Some(m);
                                    }
                                }
                            });
                        }

                        // Subtle divider
                        let (div2_r, _) =
                            ui.allocate_exact_size(Vec2::new(popup_w, 5.0), Sense::hover());
                        ui.painter().line_segment(
                            [
                                Pos2::new(div2_r.left(), div2_r.center().y),
                                Pos2::new(div2_r.right(), div2_r.center().y),
                            ],
                            Stroke::new(1.0_f32, T::with_alpha(p.surface1, 180)),
                        );

                        // Section 3: Full Dashboards (1-6) — 2x3 grid
                        ui.label(
                            RichText::new(I::tr(lang, "mode.group.classic"))
                                .color(p.subtext0)
                                .size(10.0),
                        );
                        let cls_hints = ["1", "2", "3", "4", "5", "6"];
                        for row_idx in 0..3 {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = col_gap;
                                for col_idx in 0..2 {
                                    let idx = row_idx * 2 + col_idx;
                                    let m = UiMode::CLASSIC[idx];
                                    if mode_grid_card(
                                        ui,
                                        Vec2::new(card_w, 24.0),
                                        I::tr(lang, m.label_key()),
                                        cls_hints[idx],
                                        m == self.mode,
                                        &p,
                                    )
                                    .on_hover_text(I::tr(lang, m.menu_key()))
                                    .clicked()
                                    {
                                        picked = Some(m);
                                    }
                                }
                            });
                        }
                    });
            });

        if let Some(m) = picked {
            self.set_mode(ctx, m);
            return;
        }

        // Close on outside click
        if ctx.input(|i| i.pointer.any_pressed()) {
            if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                if !area_resp.response.rect.contains(pos) && !self.mode_btn_rect.contains(pos) {
                    self.mode_picker_open = false;
                }
            }
        }
    }

    /// Compact Settings Popup featuring a 2x4 Theme Swatch Grid + Minimal Hover Header toggle.
    fn render_settings_popup(&mut self, ctx: &egui::Context) {
        if !self.settings_open {
            return;
        }
        let p = self.palette;
        let lang = self.lang;
        let screen = ctx.screen_rect();
        const FRAME_PAD: f32 = 16.0;
        let popup_w = (screen.width() - FRAME_PAD - 8.0).clamp(198.0, 248.0);
        let outer_w = popup_w + FRAME_PAD;
        let x = (self.cfg_btn_rect.right() - outer_w)
            .min(screen.width() - outer_w - 4.0)
            .max(4.0);
        let y = (self.cfg_btn_rect.bottom() + 4.0)
            .clamp(26.0, (screen.height() - 396.0).max(26.0));

        let area_resp = egui::Area::new(Id::new("perflite_settings_popup"))
            .order(Order::Foreground)
            .fixed_pos(Pos2::new(x, y))
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(p.mantle)
                    .stroke(Stroke::new(1.0_f32, p.surface2))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(7))
                    .show(ui, |ui| {
                        ui.set_width(popup_w);
                        ui.spacing_mut().item_spacing.y = 4.0;

                        // 1. Opacity Slider (65% - 100%)
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(I::tr(lang, "menu.opacity"))
                                    .color(p.subtext1)
                                    .size(10.5),
                            );
                            let mut pct = (self.alpha * 100.0).round() as i32;
                            ui.spacing_mut().slider_width = (popup_w - 108.0).max(52.0);
                            let slider =
                                ui.add(egui::Slider::new(&mut pct, 65..=100).show_value(false));
                            if slider.changed() {
                                self.set_alpha(pct as f32 / 100.0);
                            }
                            ui.label(
                                RichText::new(format!("{pct}%"))
                                    .color(p.pink)
                                    .strong()
                                    .size(10.5),
                            );
                        });

                        ui.separator();

                        // 2. 2x4 Theme Swatch Grid (all 8 themes in ~104px)
                        ui.label(
                            RichText::new(I::tr(lang, "menu.theme"))
                                .color(p.subtext0)
                                .size(10.0),
                        );
                        let col_gap = 4.0;
                        let cell_w = (popup_w - col_gap) * 0.5;
                        for row in ThemeId::ALL.chunks(2) {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = col_gap;
                                for &tid in row {
                                    let active = tid == self.theme;
                                    let tp = T::palette(tid);
                                    let (rect, resp) = ui.allocate_exact_size(
                                        Vec2::new(cell_w, 23.0),
                                        Sense::click(),
                                    );
                                    let bg = if active {
                                        T::with_alpha(p.pink, 36)
                                    } else if resp.hovered() {
                                        T::with_alpha(p.surface0, 190)
                                    } else {
                                        T::with_alpha(p.surface0, 85)
                                    };
                                    let border = if active {
                                        Stroke::new(1.0_f32, p.pink)
                                    } else {
                                        Stroke::new(1.0_f32, T::with_alpha(p.surface2, 110))
                                    };
                                    ui.painter().rect_filled(rect, CornerRadius::same(5), bg);
                                    ui.painter().rect_stroke(
                                        rect,
                                        CornerRadius::same(5),
                                        border,
                                        StrokeKind::Inside,
                                    );

                                    // Dual-tone theme swatch dot
                                    let c = Pos2::new(rect.left() + 10.5, rect.center().y);
                                    ui.painter().circle_filled(c, 5.2, tp.base);
                                    ui.painter()
                                        .circle_stroke(c, 5.2, Stroke::new(1.3_f32, tp.mauve));
                                    ui.painter().circle_filled(c, 2.2, tp.pink);

                                    let txt_col = if active { p.text } else { p.subtext1 };
                                    ui.painter().text(
                                        Pos2::new(rect.left() + 20.0, rect.center().y),
                                        Align2::LEFT_CENTER,
                                        I::tr(lang, tid.short_i18n_key()),
                                        FontId::proportional(10.0),
                                        txt_col,
                                    );
                                    if active {
                                        ui.painter().text(
                                            Pos2::new(rect.right() - 5.5, rect.center().y),
                                            Align2::RIGHT_CENTER,
                                            "✓",
                                            FontId::proportional(10.0),
                                            p.pink,
                                        );
                                    }
                                    if resp
                                        .on_hover_text(I::tr(lang, tid.i18n_key()))
                                        .clicked()
                                    {
                                        self.set_theme(ctx, tid, false);
                                    }
                                }
                            });
                        }

                        ui.separator();

                        // 3. Language selector row
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(I::tr(lang, "menu.language"))
                                    .color(p.subtext0)
                                    .size(10.0),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                if menu_chip(ui, "EN", lang == Lang::En, &p).clicked() {
                                    self.set_language(ctx, Lang::En);
                                }
                                if menu_chip(ui, "中文", lang == Lang::Zh, &p).clicked() {
                                    self.set_language(ctx, Lang::Zh);
                                }
                            });
                        });

                        // 4. Refresh Rate row (0.5s / 1.0s / 2.0s)
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(I::tr(lang, "menu.rate"))
                                    .color(p.subtext0)
                                    .size(10.0),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 3.0;
                                for (ms, lbl) in [(2000, "2s"), (1000, "1s"), (500, "0.5s")] {
                                    if menu_chip(ui, lbl, self.interval_ms == ms, &p).clicked() {
                                        self.set_interval_ms(ms);
                                    }
                                }
                            });
                        });

                        ui.separator();

                        // 5. Toggles (including Minimal Hover Header H!)
                        if menu_toggle_row(
                            ui,
                            popup_w,
                            I::tr(lang, "menu.auto_hide_header"),
                            self.effective_auto_hide(),
                            &p,
                        )
                        .clicked()
                        {
                            self.toggle_auto_hide_header(ctx);
                        }

                        if menu_toggle_row(
                            ui,
                            popup_w,
                            I::tr(lang, "menu.opaque"),
                            self.alpha >= 0.995,
                            &p,
                        )
                        .clicked()
                        {
                            self.toggle_full_opaque();
                        }

                        if menu_toggle_row(
                            ui,
                            popup_w,
                            I::tr(lang, "menu.click_through_hint"),
                            self.click_through,
                            &p,
                        )
                        .clicked()
                        {
                            self.toggle_click_through(ctx);
                            self.settings_open = false;
                        }

                        let pause_lbl = if self.paused {
                            I::tr(lang, "menu.resume")
                        } else {
                            I::tr(lang, "menu.pause")
                        };
                        if menu_toggle_row(ui, popup_w, pause_lbl, self.paused, &p).clicked() {
                            self.toggle_pause(ctx);
                        }

                        ui.separator();

                        if menu_action_row(ui, popup_w, I::tr(lang, "menu.reset_pos"), &p).clicked()
                        {
                            self.reset_position(ctx);
                            self.settings_open = false;
                        }
                    });
            });

        // Close on outside click
        if ctx.input(|i| i.pointer.any_pressed()) {
            if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                if !area_resp.response.rect.contains(pos) && !self.cfg_btn_rect.contains(pos) {
                    self.settings_open = false;
                    self.save_config_now();
                }
            }
        }
    }

    /// Right-click anywhere floating Context Menu.
    fn render_context_menu(&mut self, ctx: &egui::Context) {
        let Some(anchor) = self.context_menu_pos else {
            return;
        };
        let p = self.palette;
        let lang = self.lang;
        let screen = ctx.screen_rect();
        const FRAME_PAD: f32 = 16.0;
        let menu_w = (screen.width() - FRAME_PAD - 8.0).clamp(198.0, 248.0);
        let outer_w = menu_w + FRAME_PAD;
        let est_h = 376.0;
        let x = anchor
            .x
            .clamp(4.0, (screen.width() - outer_w - 4.0).max(4.0));
        let y = anchor
            .y
            .clamp(4.0, (screen.height() - est_h - 4.0).max(4.0));

        let mut close_menu = false;

        let area_resp = egui::Area::new(Id::new("perflite_context_menu"))
            .order(Order::Foreground)
            .fixed_pos(Pos2::new(x, y))
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(p.mantle)
                    .stroke(Stroke::new(1.0_f32, p.surface2))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(7))
                    .show(ui, |ui| {
                        ui.set_width(menu_w);
                        ui.spacing_mut().item_spacing.y = 4.0;

                        // Row 1: 4 Pro Minimalist Mode Chips (K / L / M / N)
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 3.0;
                            let chip_w = (menu_w - 9.0) * 0.25;
                            for m in UiMode::PRO_MINIMAL {
                                if context_mode_chip(
                                    ui,
                                    Vec2::new(chip_w, 22.0),
                                    context_chip_label(m, lang),
                                    m == self.mode,
                                    true,
                                    &p,
                                )
                                .on_hover_text(I::tr(lang, m.menu_key()))
                                .clicked()
                                {
                                    self.set_mode(ctx, m);
                                    close_menu = true;
                                }
                            }
                        });

                        // Row 2: 4 Ultra-Minimal Mode Chips (G / H / I / J)
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 3.0;
                            let chip_w = (menu_w - 9.0) * 0.25;
                            for m in UiMode::MINIMAL {
                                if context_mode_chip(
                                    ui,
                                    Vec2::new(chip_w, 21.0),
                                    context_chip_label(m, lang),
                                    m == self.mode,
                                    true,
                                    &p,
                                )
                                .on_hover_text(I::tr(lang, m.menu_key()))
                                .clicked()
                                {
                                    self.set_mode(ctx, m);
                                    close_menu = true;
                                }
                            }
                        });

                        // Row 3: 6 Classic Mode Chips (A - F)
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 3.0;
                            let chip_w = (menu_w - 15.0) / 6.0;
                            for m in UiMode::CLASSIC {
                                if context_mode_chip(
                                    ui,
                                    Vec2::new(chip_w, 21.0),
                                    m.short_label(),
                                    m == self.mode,
                                    false,
                                    &p,
                                )
                                .on_hover_text(I::tr(lang, m.menu_key()))
                                .clicked()
                                {
                                    self.set_mode(ctx, m);
                                    close_menu = true;
                                }
                            }
                        });

                        ui.separator();

                        // Quick Theme cycle + 4 instant favorite theme dots
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            let favs = [
                                ThemeId::MonoDark,
                                ThemeId::PaperLight,
                                ThemeId::Macchiato,
                                ThemeId::Latte,
                            ];
                            let dots_w = (favs.len() as f32) * 20.0;
                            let btn_w = (menu_w - dots_w - 6.0).max(80.0);
                            if ui
                                .add_sized(
                                    Vec2::new(btn_w, 22.0),
                                    egui::Button::new(
                                        RichText::new(I::tr(lang, "menu.quick_theme"))
                                            .color(p.text)
                                            .size(10.0),
                                    )
                                    .fill(T::with_alpha(p.surface0, 140))
                                    .stroke(Stroke::NONE)
                                    .corner_radius(CornerRadius::same(5)),
                                )
                                .on_hover_text(I::tr(lang, "tip.theme_quick"))
                                .clicked()
                            {
                                self.cycle_theme(ctx, true);
                            }

                            for tid in favs {
                                let active = tid == self.theme;
                                let tp = T::palette(tid);
                                let (r, resp) =
                                    ui.allocate_exact_size(Vec2::new(16.0, 20.0), Sense::click());
                                let c = r.center();
                                ui.painter().circle_filled(c, 6.0, tp.base);
                                let ring_col = if active { p.pink } else { tp.mauve };
                                let ring_w = if active { 1.8_f32 } else { 1.2_f32 };
                                ui.painter()
                                    .circle_stroke(c, 6.0, Stroke::new(ring_w, ring_col));
                                ui.painter().circle_filled(c, 2.2, tp.pink);
                                if resp
                                    .on_hover_text(I::tr(lang, tid.i18n_key()))
                                    .clicked()
                                {
                                    self.set_theme(ctx, tid, true);
                                }
                            }
                        });

                        ui.separator();

                        // Quick Toggles
                        if menu_action_row(ui, menu_w, I::tr(lang, "menu.compact_toggle"), &p)
                            .clicked()
                        {
                            self.toggle_collapse_current(ctx);
                            close_menu = true;
                        }

                        if menu_toggle_row(
                            ui,
                            menu_w,
                            I::tr(lang, "menu.auto_hide_header"),
                            self.effective_auto_hide(),
                            &p,
                        )
                        .clicked()
                        {
                            self.toggle_auto_hide_header(ctx);
                            close_menu = true;
                        }

                        if menu_toggle_row(
                            ui,
                            menu_w,
                            I::tr(lang, "menu.topmost"),
                            self.topmost,
                            &p,
                        )
                        .clicked()
                        {
                            self.toggle_topmost(ctx);
                            close_menu = true;
                        }

                        let lang_label = match lang {
                            Lang::Zh => "切换英文 (English)  L",
                            Lang::En => "Switch to 中文  L",
                        };
                        if menu_action_row(ui, menu_w, lang_label, &p).clicked() {
                            self.toggle_language(ctx);
                            close_menu = true;
                        }

                        let pause_lbl = if self.paused {
                            I::tr(lang, "menu.resume")
                        } else {
                            I::tr(lang, "menu.pause")
                        };
                        if menu_toggle_row(ui, menu_w, pause_lbl, self.paused, &p).clicked() {
                            self.toggle_pause(ctx);
                            close_menu = true;
                        }

                        if menu_toggle_row(
                            ui,
                            menu_w,
                            I::tr(lang, "menu.click_through"),
                            self.click_through,
                            &p,
                        )
                        .clicked()
                        {
                            self.toggle_click_through(ctx);
                            close_menu = true;
                        }

                        ui.separator();

                        // Actions: Reset Position + [Hide to Tray | Quit]
                        if menu_action_row(ui, menu_w, I::tr(lang, "menu.reset_pos"), &p).clicked()
                        {
                            self.reset_position(ctx);
                            close_menu = true;
                        }

                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            let half_w = (menu_w - 4.0) * 0.5;
                            let hide_lbl = match lang {
                                Lang::Zh => "隐藏托盘",
                                Lang::En => "Hide",
                            };
                            let quit_lbl = match lang {
                                Lang::Zh => "退出",
                                Lang::En => "Quit",
                            };
                            if menu_action_row(ui, half_w, hide_lbl, &p).clicked() {
                                self.hide_to_tray(ctx);
                                close_menu = true;
                            }
                            if ui
                                .add_sized(
                                    Vec2::new(half_w, 21.0),
                                    egui::Button::new(
                                        RichText::new(quit_lbl).color(p.red).size(10.5),
                                    )
                                    .fill(T::with_alpha(p.red, 26))
                                    .stroke(Stroke::new(1.0_f32, T::with_alpha(p.red, 85)))
                                    .corner_radius(CornerRadius::same(5)),
                                )
                                .clicked()
                            {
                                self.quit_app(ctx);
                                close_menu = true;
                            }
                        });
                    });
            });

        if close_menu {
            self.context_menu_pos = None;
            return;
        }

        // Dismiss on outside primary click
        if ctx.input(|i| i.pointer.primary_pressed()) {
            if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                if !area_resp.response.rect.contains(pos) {
                    self.context_menu_pos = None;
                }
            }
        }
    }

    /// Subtle non-intrusive bottom-center toast pill for shortcut actions (0% CPU after expiry).
    fn render_toast(&mut self, ctx: &egui::Context) {
        let Some((msg, expires)) = self.toast.clone() else {
            return;
        };
        let now = Instant::now();
        if now >= expires {
            self.toast = None;
            return;
        }
        // Schedule a single repaint at expiry so we sleep cleanly with zero idle polling
        ctx.request_repaint_after(
            expires.saturating_duration_since(now) + Duration::from_millis(16),
        );

        let p = self.palette;
        egui::Area::new(Id::new("perflite_toast_pill"))
            .order(Order::Tooltip)
            .interactable(false)
            .anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -6.0))
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(T::with_alpha(p.crust, 236))
                    .stroke(Stroke::new(1.0_f32, T::with_alpha(p.surface2, 210)))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(10, 3))
                    .show(ui, |ui| {
                        ui.label(RichText::new(msg).color(p.text).size(10.5));
                    });
            });
    }

    fn step_capture_demo(&mut self, ctx: &egui::Context, resized_this_frame: bool) {
        let Some(cap) = self.capture.as_mut() else {
            return;
        };

        // Check if screenshot arrived in this frame's events
        let mut received_img: Option<Arc<egui::ColorImage>> = None;
        ctx.input(|i| {
            for ev in &i.events {
                if let egui::Event::Screenshot { image, .. } = ev {
                    received_img = Some(Arc::clone(image));
                }
            }
        });

        if let Some(img) = received_img {
            if let Some(shot) = cap.shots.get(cap.index) {
                let path = cap.out_dir.join(&shot.filename);
                let _ = image::save_buffer(
                    &path,
                    img.as_raw(),
                    img.size[0] as u32,
                    img.size[1] as u32,
                    image::ColorType::Rgba8,
                );
            }
            cap.index += 1;
            cap.screenshot_requested = false;
            cap.settled_frames = 0;
            cap.step_started_at = Instant::now();

            if cap.index >= cap.shots.len() {
                self.engine.stop();
                ctx.send_viewport_cmd(ViewportCommand::Close);
                return;
            }

            let next_mode = cap.shots[cap.index].mode;
            let next_theme = cap.shots[cap.index].theme;
            let next_lang = cap.shots[cap.index].lang;
            self.mode = next_mode;
            self.theme = next_theme;
            self.lang = next_lang;
            self.palette = T::palette(next_theme);
            T::apply_egui_visuals(ctx, &self.palette);
            configure_compact_styles(ctx);
            self.apply_native_effects();
            ctx.request_repaint();
            return;
        }

        if resized_this_frame {
            cap.settled_frames = 0;
        }

        // Wait >= 1.6s initially so >= 2 real telemetry ticks populate before first capture,
        // and verify viewport actually settled to target size before snapping.
        let init_ready = cap.started_at.elapsed() >= Duration::from_millis(1600);
        let step_elapsed = cap.step_started_at.elapsed();
        let step_ready = step_elapsed >= Duration::from_millis(280);
        let cur_sz = ctx.screen_rect().size();
        let size_matched = ((cur_sz.x - self.last_sent_size.x).abs() <= 4.0
            && (cur_sz.y - self.last_sent_size.y).abs() <= 4.0)
            || step_elapsed >= Duration::from_millis(900);

        if init_ready && step_ready && size_matched {
            cap.settled_frames += 1;
            if cap.settled_frames >= 3 && !cap.screenshot_requested {
                cap.screenshot_requested = true;
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
        }
        ctx.request_repaint_after(Duration::from_millis(80));
    }
}

impl eframe::App for PerfLiteApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        // Grab HWND on first frame if not available during CreationContext
        if self.hwnd.is_none() {
            if let Some(h) = extract_hwnd(frame) {
                self.hwnd = Some(h);
                if let Ok(mut guard) = self.hwnd_shared.lock() {
                    *guard = Some(h);
                }
            }
        }
        if !self.native_applied && self.hwnd.is_some() {
            self.apply_native_effects();
            self.native_applied = true;
        }

        // Resume telemetry once OS drag completes
        if self.dragging && !ctx.input(|i| i.pointer.primary_down()) {
            self.dragging = false;
            self.engine.set_drag_paused(false);
        }

        // Drain system tray & menu actions
        self.process_tray_events(ctx);

        // Keyboard shortcuts
        self.handle_shortcuts(ctx);

        // Right-click anywhere opens crisp context menu (never in --capture-demo)
        if self.capture.is_none() {
            if let Some(rpos) = ctx.input(|i| {
                if i.pointer.secondary_clicked() {
                    i.pointer.interact_pos()
                } else {
                    None
                }
            }) {
                self.context_menu_pos = Some(rpos);
                self.mode_picker_open = false;
                self.settings_open = false;
            }
        }

        // Track window moves & debounced save
        self.snap_position_if_moved(ctx);
        if let Some(due) = self.pending_save_at {
            if Instant::now() >= due {
                self.save_config_now();
            }
        }

        // Only animate at 260ms cadence in Mode F (Island); all other 13 modes sleep between ticks!
        if self.mode == UiMode::Island {
            let now = Instant::now();
            if now.duration_since(self.last_anim_tick) >= Duration::from_millis(250) {
                self.last_anim_tick = now;
                self.mode_state.anim_phase = self.mode_state.anim_phase.wrapping_add(1);
                self.mode_state.kitty_pet_ticks =
                    self.mode_state.kitty_pet_ticks.saturating_sub(1);
            }
            ctx.request_repaint_after(Duration::from_millis(260));
        }

        // Pull latest telemetry snapshot
        let snap = self.engine.latest();
        if let Some(tray) = &mut self.tray {
            tray.update_tooltip(self.mode, self.lang, &snap);
        }

        let p = self.palette;
        let auto_hide = self.effective_auto_hide();
        let target_w = target_width_for(
            self.mode,
            self.mode_state.hud_horizontal,
            self.mode_state.ribbon_compact,
        );
        let bg_fill = match self.mode {
            UiMode::Orbital | UiMode::Hud => p.crust,
            _ => p.base,
        };

        let panel_margin: i8 = if self.mode.is_minimal() { 0 } else { 2 };
        let panel_frame = egui::Frame::new()
            .fill(bg_fill)
            .inner_margin(Margin::same(panel_margin));

        let mut layout_changed = false;
        let prev_hud_horiz = self.mode_state.hud_horizontal;
        let prev_ribbon_compact = self.mode_state.ribbon_compact;
        let prev_ribbon_detail = self.mode_state.ribbon_detail;
        let prev_pulse_focus = self.mode_state.pulse_focus;
        let prev_sort = self.mode_state.sort_by;
        let mut measured_content_h = 0.0f32;

        egui::CentralPanel::default()
            .frame(panel_frame)
            .show(ctx, |ui| {
                let full_rect = ui.max_rect();

                // Background empty-space native OS drag (registered BEFORE widgets so controls win)
                let bg_drag = ui.interact(full_rect, Id::new("perflite_bg_drag"), Sense::drag());
                if bg_drag.drag_started_by(PointerButton::Primary) {
                    self.dragging = true;
                    self.engine.set_drag_paused(true);
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }

                // Surface accent trim: ZERO neon top stripe on Minimalist modes (G-J, K-N)!
                if !self.mode.is_minimal() {
                    let painter = ui.painter();
                    match self.mode {
                        UiMode::Orbital => {
                            painter.rect_stroke(
                                full_rect.shrink(0.5),
                                CornerRadius::ZERO,
                                Stroke::new(1.0_f32, T::with_alpha(p.blue, 175)),
                                StrokeKind::Inside,
                            );
                        }
                        UiMode::Hud => {
                            painter.line_segment(
                                [
                                    Pos2::new(full_rect.left(), full_rect.top() + 1.0),
                                    Pos2::new(full_rect.right(), full_rect.top() + 1.0),
                                ],
                                Stroke::new(2.0_f32, T::with_alpha(p.pink, 195)),
                            );
                        }
                        _ => {
                            let accent = if self.mode == UiMode::Gauges {
                                p.teal
                            } else {
                                p.pink
                            };
                            let alpha = if matches!(self.mode, UiMode::Drawer | UiMode::Island) {
                                210
                            } else {
                                135
                            };
                            painter.line_segment(
                                [
                                    Pos2::new(full_rect.left() + 10.0, full_rect.top() + 1.0),
                                    Pos2::new(full_rect.right() - 10.0, full_rect.top() + 1.0),
                                ],
                                Stroke::new(2.0_f32, T::with_alpha(accent, alpha)),
                            );
                        }
                    }
                }

                // Measure unconstrained natural content height
                let content_resp = ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = if self.mode.is_minimal() { 0.0 } else { 2.0 };

                    if !auto_hide {
                        self.render_titlebar(ui, ctx, &snap, target_w);
                    }

                    let changed = match self.mode {
                        UiMode::Dock => {
                            modes::dock::render(ui, &snap, &mut self.mode_state, &p, self.lang)
                        }
                        UiMode::Orbital => {
                            modes::orbital::render(ui, &snap, &mut self.mode_state, &p, self.lang)
                        }
                        UiMode::Drawer => {
                            modes::drawer::render(ui, &snap, &mut self.mode_state, &p, self.lang)
                        }
                        UiMode::Gauges => {
                            modes::gauges::render(ui, &snap, &mut self.mode_state, &p, self.lang)
                        }
                        UiMode::Hud => {
                            modes::hud::render(ui, &snap, &mut self.mode_state, &p, self.lang)
                        }
                        UiMode::Island => {
                            modes::island::render(ui, &snap, &mut self.mode_state, &p, self.lang)
                        }
                        UiMode::Ribbon => {
                            modes::ribbon::render(ui, &snap, &mut self.mode_state, &p, self.lang)
                        }
                        UiMode::Swiss => {
                            modes::swiss::render(ui, &snap, &mut self.mode_state, &p, self.lang)
                        }
                        UiMode::Rings => {
                            modes::rings::render(ui, &snap, &mut self.mode_state, &p, self.lang)
                        }
                        UiMode::Pulse => {
                            modes::pulse::render(ui, &snap, &mut self.mode_state, &p, self.lang)
                        }
                        UiMode::Spec => {
                            modes::spec::render(ui, &snap, &mut self.mode_state, &p, self.lang)
                        }
                        UiMode::Ledger => {
                            modes::ledger::render(ui, &snap, &mut self.mode_state, &p, self.lang)
                        }
                        UiMode::Rail => {
                            modes::rail::render(ui, &snap, &mut self.mode_state, &p, self.lang)
                        }
                        UiMode::Tty => {
                            modes::tty::render(ui, &snap, &mut self.mode_state, &p, self.lang)
                        }
                    };
                    if changed {
                        layout_changed = true;
                    }
                });

                let extra_pad = if self.mode.is_minimal() { 0.0 } else { 8.0 };
                measured_content_h = (content_resp.response.rect.height() + extra_pad).ceil();
            });

        // Persist mode sub-state transitions (width anchor is unified below!)
        if layout_changed
            || self.mode_state.hud_horizontal != prev_hud_horiz
            || self.mode_state.ribbon_compact != prev_ribbon_compact
            || self.mode_state.ribbon_detail != prev_ribbon_detail
            || self.mode_state.pulse_focus != prev_pulse_focus
            || self.mode_state.sort_by != prev_sort
        {
            self.save_config_now();
        }

        // Hover-only floating micro-toolbar when auto_hide_header is active (never in capture-demo)
        if auto_hide {
            let show_hover_bar = self.capture.is_none()
                && (ctx.input(|i| i.pointer.hover_pos().is_some())
                    || self.mode_picker_open
                    || self.settings_open
                    || self.context_menu_pos.is_some());
            if show_hover_bar {
                self.render_hover_micro_toolbar(ctx);
            }
        }

        // Render foreground popups, context menu, and feedback toast
        self.render_mode_picker_popup(ctx);
        self.render_settings_popup(ctx);
        self.render_context_menu(ctx);
        self.render_toast(ctx);

        // Dynamic exact window sizing per mode (temporarily expanding width/height while a popup is open!)
        let new_target_w = target_width_for(
            self.mode,
            self.mode_state.hud_horizontal,
            self.mode_state.ribbon_compact,
        );
        let max_h = self
            .work_area_logical(ctx)
            .map(|wa| (wa.height() - 24.0).max(200.0))
            .unwrap_or(1000.0);
        let popup_min_w: f32 = if self.mode_picker_open {
            276.0
        } else if self.settings_open || self.context_menu_pos.is_some() {
            272.0
        } else {
            0.0
        };
        let popup_min_h: f32 = if self.settings_open {
            436.0
        } else if self.mode_picker_open {
            324.0
        } else if self.context_menu_pos.is_some() {
            392.0
        } else {
            0.0
        };
        let min_h = if self.mode.is_minimal() && auto_hide {
            30.0
        } else {
            62.0
        };
        let desired_w = new_target_w.max(popup_min_w);
        let desired_h = measured_content_h.max(popup_min_h).clamp(min_h, max_h);

        // First-frame initial placement OR clamping saved config.json position against work area
        // so switching from a narrower mode (e.g. Swiss/Hud -> Ribbon) never spawns off-screen!
        if !self.initial_positioned {
            self.initial_positioned = true;
            if self.capture.is_some() || self.last_outer_pos.is_none() {
                self.reset_position(ctx);
            } else {
                let actual_pos = ctx
                    .input(|i| i.viewport().outer_rect)
                    .map(|r| r.min)
                    .or(self.last_outer_pos);
                if let Some(pos) = actual_pos {
                    if let Some(wa) = self.work_area_logical(ctx) {
                        let cx = pos
                            .x
                            .clamp(wa.left(), (wa.right() - desired_w).max(wa.left()));
                        let cy = pos
                            .y
                            .clamp(wa.top(), (wa.bottom() - desired_h).max(wa.top()));
                        let clamped = Pos2::new(cx, cy);
                        self.last_outer_pos = Some(clamped);
                        if (clamped.x - pos.x).abs() > 0.5 || (clamped.y - pos.y).abs() > 0.5 {
                            self.suppress_snap_until =
                                Some(Instant::now() + Duration::from_millis(220));
                            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(clamped));
                            ctx.request_repaint();
                        }
                    }
                }
            }
        }

        let prev_w = self.last_sent_size.x;
        let w_diff = (desired_w - prev_w).abs();
        let h_diff = (desired_h - self.last_sent_size.y).abs();
        let resized_this_frame = w_diff > 0.5 || h_diff > 1.5;
        if resized_this_frame {
            if w_diff > 0.5 && prev_w > 0.5 && self.capture.is_none() {
                if let Some(pos) = self.current_outer_pos(ctx) {
                    self.anchor_adjust_x(ctx, pos, prev_w, desired_w);
                    if !self.settings_open
                        && !self.mode_picker_open
                        && self.context_menu_pos.is_none()
                    {
                        self.schedule_config_save();
                    }
                }
            }
            self.last_sent_size = Vec2::new(desired_w, desired_h);
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(self.last_sent_size));
            ctx.request_repaint();
        }

        // Optional automated screenshot capture mode
        self.step_capture_demo(ctx, resized_this_frame);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_config_now();
        self.engine.stop();
        self.tray = None;
    }
}

fn extract_hwnd(handle: &impl HasWindowHandle) -> Option<isize> {
    if let Ok(wh) = handle.window_handle() {
        if let RawWindowHandle::Win32(win32) = wh.as_raw() {
            return Some(win32.hwnd.get());
        }
    }
    None
}

fn micro_bar_btn(
    ui: &mut egui::Ui,
    text: &str,
    active: bool,
    danger: bool,
    p: &Palette,
) -> egui::Response {
    let (fill, fg) = if active {
        (T::with_alpha(p.pink, 46), p.pink)
    } else {
        (Color32::TRANSPARENT, p.subtext0)
    };
    let resp = ui.add(
        egui::Button::new(RichText::new(text).color(fg).size(10.5))
            .fill(fill)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(4))
            .min_size(Vec2::new(18.0, 18.0)),
    );
    if resp.hovered() && !active {
        let hover_col = if danger { p.red } else { p.text };
        ui.painter().rect_filled(
            resp.rect,
            CornerRadius::same(4),
            T::with_alpha(p.surface0, 220),
        );
        ui.painter().text(
            resp.rect.center(),
            Align2::CENTER_CENTER,
            text,
            FontId::proportional(10.5),
            hover_col,
        );
    }
    resp
}

fn mode_grid_card(
    ui: &mut egui::Ui,
    size: Vec2,
    label: &str,
    key_hint: &str,
    active: bool,
    p: &Palette,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let bg = if active {
        T::with_alpha(p.pink, 38)
    } else if resp.hovered() {
        T::with_alpha(p.surface0, 195)
    } else {
        T::with_alpha(p.surface0, 95)
    };
    let border = if active {
        Stroke::new(1.0_f32, p.pink)
    } else {
        Stroke::new(1.0_f32, T::with_alpha(p.surface2, 110))
    };
    ui.painter().rect_filled(rect, CornerRadius::same(5), bg);
    ui.painter()
        .rect_stroke(rect, CornerRadius::same(5), border, StrokeKind::Inside);

    let txt_col = if active { p.text } else { p.subtext1 };
    ui.painter().text(
        Pos2::new(rect.left() + 7.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(10.5),
        txt_col,
    );
    ui.painter().text(
        Pos2::new(rect.right() - 6.0, rect.center().y),
        Align2::RIGHT_CENTER,
        key_hint,
        FontId::monospace(9.5),
        if active { p.pink } else { p.overlay0 },
    );
    resp
}

fn context_chip_label(mode: UiMode, lang: Lang) -> &'static str {
    match (mode, lang) {
        (UiMode::Spec, Lang::Zh) => "K 规格",
        (UiMode::Spec, Lang::En) => "K Spec",
        (UiMode::Ledger, Lang::Zh) => "L 横台",
        (UiMode::Ledger, Lang::En) => "L Ledger",
        (UiMode::Rail, Lang::Zh) => "M 纵尺",
        (UiMode::Rail, Lang::En) => "M Rail",
        (UiMode::Tty, Lang::Zh) => "N 终端",
        (UiMode::Tty, Lang::En) => "N TTY",
        (UiMode::Ribbon, Lang::Zh) => "G 微条",
        (UiMode::Ribbon, Lang::En) => "G Ribbon",
        (UiMode::Swiss, Lang::Zh) => "H 瑞士",
        (UiMode::Swiss, Lang::En) => "H Swiss",
        (UiMode::Rings, Lang::Zh) => "I 圆环",
        (UiMode::Rings, Lang::En) => "I Rings",
        (UiMode::Pulse, Lang::Zh) => "J 曲线",
        (UiMode::Pulse, Lang::En) => "J Pulse",
        _ => mode.short_label(),
    }
}

fn context_mode_chip(
    ui: &mut egui::Ui,
    size: Vec2,
    label: &str,
    active: bool,
    primary_row: bool,
    p: &Palette,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let (fill, fg, border_col) = if active {
        (T::with_alpha(p.pink, 46), p.pink, p.pink)
    } else if resp.hovered() {
        (
            T::with_alpha(p.surface0, 210),
            p.text,
            T::with_alpha(p.surface2, 175),
        )
    } else if primary_row {
        (
            T::with_alpha(p.surface0, 155),
            p.text,
            T::with_alpha(p.surface2, 115),
        )
    } else {
        (
            T::with_alpha(p.surface0, 120),
            p.subtext1,
            T::with_alpha(p.surface2, 95),
        )
    };
    let radius = if primary_row { 5 } else { 4 };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(radius), fill);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(radius),
        Stroke::new(1.0_f32, border_col),
        StrokeKind::Inside,
    );
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(if primary_row { 9.5 } else { 10.0 }),
        fg,
    );
    resp
}

fn title_icon_btn(
    ui: &mut egui::Ui,
    text: &str,
    active: bool,
    danger: bool,
    p: &Palette,
) -> egui::Response {
    let (fill, fg, stroke) = if active {
        (
            T::with_alpha(p.pink, 52),
            p.pink,
            Stroke::new(1.0_f32, T::with_alpha(p.pink, 128)),
        )
    } else {
        (Color32::TRANSPARENT, p.subtext0, Stroke::NONE)
    };
    let btn = egui::Button::new(RichText::new(text).color(fg).size(11.5))
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(5))
        .min_size(Vec2::new(22.0, 22.0));
    let resp = ui.add(btn);
    if resp.hovered() && !active {
        let hover_col = if danger { p.red } else { p.pink };
        ui.painter().rect_filled(
            resp.rect,
            CornerRadius::same(5),
            T::with_alpha(p.surface0, 215),
        );
        ui.painter().text(
            resp.rect.center(),
            Align2::CENTER_CENTER,
            text,
            FontId::proportional(11.5),
            hover_col,
        );
    }
    resp
}

fn pill_btn(
    ui: &mut egui::Ui,
    text: &str,
    fill: Color32,
    fg: Color32,
    border: Color32,
    font_size: f32,
) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).color(fg).strong().size(font_size))
            .fill(fill)
            .stroke(Stroke::new(1.0_f32, border))
            .corner_radius(CornerRadius::same(5))
            .min_size(Vec2::new(22.0, 21.0)),
    )
}

fn menu_chip(ui: &mut egui::Ui, text: &str, active: bool, p: &Palette) -> egui::Response {
    let (fill, fg, border) = if active {
        (T::with_alpha(p.pink, 52), p.pink, T::with_alpha(p.pink, 155))
    } else {
        (
            T::with_alpha(p.surface0, 170),
            p.subtext1,
            T::with_alpha(p.surface2, 95),
        )
    };
    ui.add(
        egui::Button::new(RichText::new(text).color(fg).size(10.0))
            .fill(fill)
            .stroke(Stroke::new(1.0_f32, border))
            .corner_radius(CornerRadius::same(5)),
    )
}

fn menu_toggle_row(
    ui: &mut egui::Ui,
    width: f32,
    text: &str,
    checked: bool,
    p: &Palette,
) -> egui::Response {
    let prefix = if checked { "☑ " } else { "☐ " };
    let fg = if checked { p.pink } else { p.text };
    let fill = if checked {
        T::with_alpha(p.pink, 28)
    } else {
        Color32::TRANSPARENT
    };
    ui.add_sized(
        Vec2::new(width, 21.0),
        egui::Button::new(RichText::new(format!("{prefix}{text}")).color(fg).size(10.5))
            .fill(fill)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(5)),
    )
}

fn menu_action_row(ui: &mut egui::Ui, width: f32, text: &str, p: &Palette) -> egui::Response {
    ui.add_sized(
        Vec2::new(width, 21.0),
        egui::Button::new(RichText::new(text).color(p.subtext1).size(10.5))
            .fill(T::with_alpha(p.surface0, 120))
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(5)),
    )
}

fn configure_compact_styles(ctx: &egui::Context) {
    ctx.style_mut(|s| {
        s.spacing.button_padding = Vec2::new(6.0, 2.0);
        s.spacing.item_spacing = Vec2::new(6.0, 5.0);
        s.text_styles
            .insert(egui::TextStyle::Body, FontId::proportional(11.5));
        s.text_styles
            .insert(egui::TextStyle::Button, FontId::proportional(11.0));
        s.text_styles
            .insert(egui::TextStyle::Small, FontId::proportional(10.0));
        s.text_styles
            .insert(egui::TextStyle::Monospace, FontId::monospace(11.5));
        s.text_styles
            .insert(egui::TextStyle::Heading, FontId::proportional(13.5));
    });
}

/// Load system JetBrains Mono (fallback Consolas) + Microsoft YaHei UI + Segoe UI Symbol
/// so tabular monospace metrics, Chinese text, and UI icons render crisp with zero tofu boxes.
fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    let win_fonts = std::env::var_os("WINDIR")
        .map(|w| PathBuf::from(w).join("Fonts"))
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows\Fonts"));
    let local_fonts = std::env::var_os("LOCALAPPDATA")
        .map(|d| PathBuf::from(d).join("Microsoft").join("Windows").join("Fonts"));

    let mut search_dirs = Vec::with_capacity(2);
    if let Some(local) = local_fonts {
        search_dirs.push(local);
    }
    search_dirs.push(win_fonts.clone());

    let mut prepend_chain: Vec<String> = Vec::with_capacity(3);

    // 1. Primary monospace: JetBrains Mono (Regular preferred), fallback Consolas / Cascadia Mono
    let mono_path = find_jetbrains_mono(&search_dirs).or_else(|| {
        ["consola.ttf", "CascadiaMono.ttf", "lucon.ttf"]
            .iter()
            .map(|f| win_fonts.join(f))
            .find(|p| p.is_file())
    });
    if let Some(path) = mono_path {
        if let Ok(bytes) = fs::read(&path) {
            fonts
                .font_data
                .insert("mono_primary".to_owned(), FontData::from_owned(bytes).into());
            prepend_chain.push("mono_primary".to_owned());
        }
    }

    // 2. Chinese UI font: Microsoft YaHei (msyh.ttc) with fallbacks
    let cjk_candidates = [
        win_fonts.join("msyh.ttc"),
        win_fonts.join("msyhl.ttc"),
        win_fonts.join("simhei.ttf"),
        win_fonts.join("Deng.ttf"),
    ];
    if let Some(path) = cjk_candidates.into_iter().find(|p| p.is_file()) {
        if let Ok(bytes) = fs::read(&path) {
            let mut data = FontData::from_owned(bytes);
            if path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.eq_ignore_ascii_case("msyh.ttc"))
            {
                // Index 1 in msyh.ttc is Microsoft YaHei UI (crisp compact CJK metrics)
                data.index = 1;
            }
            fonts.font_data.insert("cjk_zh".to_owned(), data.into());
            prepend_chain.push("cjk_zh".to_owned());
        }
    }

    // 3. Monochrome Windows UI symbols (📌, ⚙, ⚡, 🔋, ♥, ✦, ⇄, etc.)
    let sym_path = win_fonts.join("seguisym.ttf");
    if sym_path.is_file() {
        if let Ok(bytes) = fs::read(&sym_path) {
            fonts
                .font_data
                .insert("win_sym".to_owned(), FontData::from_owned(bytes).into());
            prepend_chain.push("win_sym".to_owned());
        }
    }

    if !prepend_chain.is_empty() {
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            if let Some(list) = fonts.families.get_mut(&family) {
                for (idx, name) in prepend_chain.iter().enumerate() {
                    list.insert(idx, name.clone());
                }
            }
        }
    }

    ctx.set_fonts(fonts);
}

fn find_jetbrains_mono(dirs: &[PathBuf]) -> Option<PathBuf> {
    let mut regular_match: Option<PathBuf> = None;
    let mut plain_match: Option<PathBuf> = None;
    let mut any_match: Option<PathBuf> = None;

    for dir in dirs {
        scan_dir_for_jetbrains(dir, &mut regular_match, &mut plain_match, &mut any_match);
        if regular_match.is_some() {
            return regular_match;
        }
    }
    plain_match.or(any_match)
}

fn scan_dir_for_jetbrains(
    dir: &Path,
    regular: &mut Option<PathBuf>,
    plain: &mut Option<PathBuf>,
    any: &mut Option<PathBuf>,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let lower = name.to_ascii_lowercase();
        if !lower.contains("jetbrainsmono") || !lower.ends_with(".ttf") {
            continue;
        }
        if lower.contains("regular") && !lower.contains("mono-") || lower.ends_with("-regular.ttf")
        {
            *regular = Some(path);
            return;
        }
        if !lower.contains("bold") && !lower.contains("italic") && plain.is_none() {
            *plain = Some(path.clone());
        }
        if any.is_none() {
            *any = Some(path);
        }
    }
}
