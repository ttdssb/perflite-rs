#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod i18n;
mod modes;
mod telemetry;
mod theme;
mod widgets;
mod win_native;

use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui;

use crate::app::{target_width_for, PerfLiteApp};
use crate::config::{AppConfig, MAX_SCALE, MIN_SCALE};
use crate::i18n::Lang;
use crate::modes::UiMode;
use crate::theme::ThemeId;

pub const CAT_ICON_PNG: &[u8] = include_bytes!("../assets/perflite_cat.png");

#[derive(Clone, Debug, Default)]
pub struct LaunchArgs {
    pub mode: Option<UiMode>,
    pub lang: Option<Lang>,
    pub theme: Option<ThemeId>,
    pub scale: Option<f32>,
    pub capture_demo: Option<PathBuf>,
    pub ribbon_compact: Option<bool>,
    pub ribbon_detail: Option<bool>,
    pub auto_hide_header: Option<bool>,
    pub show_help: bool,
}

fn print_help() {
    println!(
        "PerfLite-RS — Native Windows 11 Performance Monitor\n\
         \n\
         OPTIONS:\n\
           --mode <MODE>            UI mode (spec|ledger|rail|tty|ribbon|swiss|rings|pulse|dock|orbital|drawer|gauges|hud|island):\n\
                                    Pro Minimal:   spec (k/f1), ledger (l/f2), rail (m/f3), tty (n/f4)\n\
                                    Ultra-Minimal: ribbon (g/7), swiss (h/8), rings (i/9), pulse (j/0)\n\
                                    Classic:       dock (a/1), orbital (b/2), drawer (c/3),\n\
                                                   gauges (d/4), hud (e/5), island (f/6)\n\
           --theme <THEME>          Color theme:\n\
                                    macchiato, mocha, latte, tokyo, nord, gruvbox,\n\
                                    mono_dark (mono), paper_light (paper)\n\
           --lang <LANG>            Interface language: zh | en\n\
           --scale <FLOAT>          Window vector scale factor (0.65..=1.80, e.g. 0.75, 1.0, 1.35)\n\
           --ribbon-compact         Start Zen Ribbon in ultra-compact Nano Badge state\n\
           --ribbon-detail          Start Zen Ribbon with the single-line detail strip open\n\
           --auto-hide-header       Force hover-only minimal floating toolbar on all modes\n\
           --pinned-header          Pin the classic titlebar on all modes\n\
           --capture-demo <DIR>     Capture automated screenshots to <DIR> and exit\n\
           -h, --help               Print this help message"
    );
}

fn parse_cli_args() -> LaunchArgs {
    let mut parsed = LaunchArgs::default();
    let mut args = std::env::args().skip(1);

    while let Some(arg) = args.next() {
        if arg == "-h" || arg == "--help" {
            parsed.show_help = true;
        } else if let Some(val) = arg.strip_prefix("--mode=") {
            parsed.mode = Some(UiMode::from_str(val));
        } else if arg == "--mode" {
            if let Some(val) = args.next() {
                parsed.mode = Some(UiMode::from_str(&val));
            }
        } else if let Some(val) = arg.strip_prefix("--lang=") {
            parsed.lang = Some(Lang::from_str(val));
        } else if arg == "--lang" {
            if let Some(val) = args.next() {
                parsed.lang = Some(Lang::from_str(&val));
            }
        } else if let Some(val) = arg.strip_prefix("--theme=") {
            parsed.theme = Some(ThemeId::from_str(val));
        } else if arg == "--theme" {
            if let Some(val) = args.next() {
                parsed.theme = Some(ThemeId::from_str(&val));
            }
        } else if let Some(val) = arg.strip_prefix("--scale=") {
            parsed.scale = parse_scale_arg(val);
        } else if arg == "--scale" {
            if let Some(val) = args.next() {
                parsed.scale = parse_scale_arg(&val);
            }
        } else if arg == "--ribbon-compact" {
            parsed.ribbon_compact = Some(true);
        } else if arg == "--ribbon-detail" {
            parsed.ribbon_detail = Some(true);
        } else if arg == "--auto-hide-header" {
            parsed.auto_hide_header = Some(true);
        } else if arg == "--pinned-header" {
            parsed.auto_hide_header = Some(false);
        } else if let Some(val) = arg.strip_prefix("--capture-demo=") {
            parsed.capture_demo = Some(PathBuf::from(val));
        } else if arg == "--capture-demo" || arg == "--screenshot-test" {
            if let Some(val) = args.next() {
                parsed.capture_demo = Some(PathBuf::from(val));
            }
        } else if let Some(val) = arg.strip_prefix("--screenshot-test=") {
            parsed.capture_demo = Some(PathBuf::from(val));
        }
    }

    parsed
}

fn parse_scale_arg(raw: &str) -> Option<f32> {
    raw.trim()
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite())
        .map(|v| (v.clamp(MIN_SCALE, MAX_SCALE) * 100.0).round() / 100.0)
}

fn load_window_icon() -> Option<egui::IconData> {
    let img = image::load_from_memory_with_format(CAT_ICON_PNG, image::ImageFormat::Png).ok()?;
    let resized = img.resize_exact(64, 64, image::imageops::FilterType::Lanczos3);
    let rgba = resized.into_rgba8();
    let (width, height) = rgba.dimensions();
    Some(egui::IconData {
        rgba: rgba.into_raw(),
        width,
        height,
    })
}

fn initial_height_hint(
    mode: UiMode,
    cfg: &AppConfig,
    ribbon_compact: bool,
    ribbon_detail: bool,
    auto_hide_header: Option<bool>,
) -> f32 {
    let hidden_header = auto_hide_header.unwrap_or_else(|| mode.is_minimal());
    let header_bonus: f32 = if mode.is_minimal() && !hidden_header {
        32.0
    } else if !mode.is_minimal() && hidden_header {
        -30.0
    } else {
        0.0
    };
    let base: f32 = match mode {
        UiMode::Dock => {
            if cfg.dock_mini {
                84.0
            } else {
                710.0
            }
        }
        UiMode::Orbital => 520.0,
        UiMode::Drawer => {
            if cfg.drawer_open {
                470.0
            } else {
                82.0
            }
        }
        UiMode::Gauges => 510.0,
        UiMode::Hud => {
            if cfg.hud_horizontal {
                78.0
            } else {
                440.0
            }
        }
        UiMode::Island => {
            if cfg.island_expanded {
                430.0
            } else {
                122.0
            }
        }
        UiMode::Ribbon => {
            if ribbon_compact {
                34.0
            } else if ribbon_detail {
                68.0
            } else {
                42.0
            }
        }
        UiMode::Swiss => 236.0,
        UiMode::Rings => 268.0,
        UiMode::Pulse => 208.0,
        UiMode::Spec => 510.0,
        UiMode::Ledger => 315.0,
        UiMode::Rail => 430.0,
        UiMode::Tty => 320.0,
    };
    (base + header_bonus).max(32.0)
}

fn main() -> eframe::Result<()> {
    let launch = parse_cli_args();
    if launch.show_help {
        print_help();
        return Ok(());
    }

    let cfg = AppConfig::load();
    let initial_mode = launch.mode.unwrap_or_else(|| {
        if launch.capture_demo.is_some() {
            UiMode::Spec
        } else {
            cfg.mode
        }
    });
    let initial_ribbon_compact = launch.ribbon_compact.unwrap_or(cfg.ribbon_compact);
    let initial_ribbon_detail = launch.ribbon_detail.unwrap_or(cfg.ribbon_detail);
    let initial_auto_hide = launch.auto_hide_header.or(cfg.auto_hide_header);

    let initial_scale = launch
        .scale
        .unwrap_or_else(|| cfg.scale_for(initial_mode))
        .clamp(MIN_SCALE, MAX_SCALE);

    let initial_w = target_width_for(initial_mode, cfg.hud_horizontal, initial_ribbon_compact);
    let initial_h = initial_height_hint(
        initial_mode,
        &cfg,
        initial_ribbon_compact,
        initial_ribbon_detail,
        initial_auto_hide,
    );
    // At startup window creation egui_ctx.zoom_factor() is still 1.0, so winit maps
    // ViewportBuilder logical sizes by native_pixels_per_point only; multiply by initial_scale
    // so the initial OS physical size matches the scaled vector layout from frame 0.
    let init_win_w = (initial_w * initial_scale).round().max(130.0);
    let init_win_h = (initial_h * initial_scale).round().max(22.0);

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("PerfLite")
        .with_decorations(false)
        .with_resizable(true)
        .with_taskbar(false)
        .with_transparent(false)
        .with_inner_size([init_win_w, init_win_h])
        .with_min_inner_size([130.0, 22.0]);

    if cfg.topmost {
        viewport = viewport.with_always_on_top();
    }
    if let (Some(x), Some(y)) = (cfg.x, cfg.y) {
        viewport = viewport.with_position([x, y]);
    }
    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        persist_window: false,
        ..Default::default()
    };

    eframe::run_native(
        "PerfLite",
        options,
        Box::new(move |cc| Ok(Box::new(PerfLiteApp::new(cc, cfg, launch)))),
    )
}
