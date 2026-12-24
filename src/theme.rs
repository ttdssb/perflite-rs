//! Multi-theme palette registry (Catppuccin Macchiato/Mocha/Latte, Tokyo Night, Nord, Gruvbox,
//! Mono Dark, Paper Light) and formatting helpers for PerfLite.

use eframe::egui::{self, Color32, CornerRadius, Shadow, Stroke, Visuals};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeId {
    #[default]
    Macchiato,
    Mocha,
    Latte,
    Tokyo,
    Nord,
    Gruvbox,
    MonoDark,
    PaperLight,
}

impl ThemeId {
    pub const ALL: [ThemeId; 8] = [
        ThemeId::Macchiato,
        ThemeId::Mocha,
        ThemeId::Latte,
        ThemeId::Tokyo,
        ThemeId::Nord,
        ThemeId::Gruvbox,
        ThemeId::MonoDark,
        ThemeId::PaperLight,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            ThemeId::Macchiato => "macchiato",
            ThemeId::Mocha => "mocha",
            ThemeId::Latte => "latte",
            ThemeId::Tokyo => "tokyo",
            ThemeId::Nord => "nord",
            ThemeId::Gruvbox => "gruvbox",
            ThemeId::MonoDark => "mono_dark",
            ThemeId::PaperLight => "paper_light",
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "mocha" => ThemeId::Mocha,
            "latte" => ThemeId::Latte,
            "tokyo" | "tokyonight" | "tokyo_night" | "tokyo-night" => ThemeId::Tokyo,
            "nord" => ThemeId::Nord,
            "gruvbox" => ThemeId::Gruvbox,
            "mono_dark" | "mono-dark" | "monodark" | "mono" => ThemeId::MonoDark,
            "paper_light" | "paper-light" | "paperlight" | "paper" => ThemeId::PaperLight,
            _ => ThemeId::Macchiato,
        }
    }

    pub fn next(self) -> Self {
        match self {
            ThemeId::Macchiato => ThemeId::Mocha,
            ThemeId::Mocha => ThemeId::Latte,
            ThemeId::Latte => ThemeId::Tokyo,
            ThemeId::Tokyo => ThemeId::Nord,
            ThemeId::Nord => ThemeId::Gruvbox,
            ThemeId::Gruvbox => ThemeId::MonoDark,
            ThemeId::MonoDark => ThemeId::PaperLight,
            ThemeId::PaperLight => ThemeId::Macchiato,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            ThemeId::Macchiato => ThemeId::PaperLight,
            ThemeId::Mocha => ThemeId::Macchiato,
            ThemeId::Latte => ThemeId::Mocha,
            ThemeId::Tokyo => ThemeId::Latte,
            ThemeId::Nord => ThemeId::Tokyo,
            ThemeId::Gruvbox => ThemeId::Nord,
            ThemeId::MonoDark => ThemeId::Gruvbox,
            ThemeId::PaperLight => ThemeId::MonoDark,
        }
    }

    pub fn i18n_key(self) -> &'static str {
        match self {
            ThemeId::Macchiato => "theme.macchiato",
            ThemeId::Mocha => "theme.mocha",
            ThemeId::Latte => "theme.latte",
            ThemeId::Tokyo => "theme.tokyo",
            ThemeId::Nord => "theme.nord",
            ThemeId::Gruvbox => "theme.gruvbox",
            ThemeId::MonoDark => "theme.mono_dark",
            ThemeId::PaperLight => "theme.paper_light",
        }
    }

    pub fn short_i18n_key(self) -> &'static str {
        match self {
            ThemeId::Macchiato => "theme.short.macchiato",
            ThemeId::Mocha => "theme.short.mocha",
            ThemeId::Latte => "theme.short.latte",
            ThemeId::Tokyo => "theme.short.tokyo",
            ThemeId::Nord => "theme.short.nord",
            ThemeId::Gruvbox => "theme.short.gruvbox",
            ThemeId::MonoDark => "theme.short.mono_dark",
            ThemeId::PaperLight => "theme.short.paper_light",
        }
    }
}

#[derive(Copy, Clone, Debug)]
pub struct Palette {
    pub is_dark: bool,
    pub crust: Color32,
    pub mantle: Color32,
    pub base: Color32,
    pub surface0: Color32,
    pub surface1: Color32,
    pub surface2: Color32,
    pub overlay0: Color32,
    pub subtext0: Color32,
    pub subtext1: Color32,
    pub text: Color32,
    pub pink: Color32,
    pub mauve: Color32,
    pub blue: Color32,
    pub lavender: Color32,
    pub teal: Color32,
    pub green: Color32,
    pub yellow: Color32,
    pub peach: Color32,
    pub red: Color32,
    pub kitty_top: Color32,
    pub kitty_bot: Color32,
    pub kitty_ear: Color32,
    pub kitty_eye: Color32,
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb(
        ((hex >> 16) & 0xFF) as u8,
        ((hex >> 8) & 0xFF) as u8,
        (hex & 0xFF) as u8,
    )
}

pub fn palette(id: ThemeId) -> Palette {
    match id {
        ThemeId::Macchiato => Palette {
            is_dark: true,
            crust: rgb(0x181926),
            mantle: rgb(0x1E2030),
            base: rgb(0x24273A),
            surface0: rgb(0x363A4F),
            surface1: rgb(0x494D64),
            surface2: rgb(0x5B6078),
            overlay0: rgb(0x6E738D),
            subtext0: rgb(0xA5ADCB),
            subtext1: rgb(0xB8C0E0),
            text: rgb(0xCAD3F5),
            pink: rgb(0xF5C2E7),
            mauve: rgb(0xC6A0F6),
            blue: rgb(0x8AADF4),
            lavender: rgb(0xB7BDF8),
            teal: rgb(0x8BD5CA),
            green: rgb(0xA6DA95),
            yellow: rgb(0xEED49F),
            peach: rgb(0xF5A97F),
            red: rgb(0xED8796),
            kitty_top: rgb(0xFCE2F3),
            kitty_bot: rgb(0xEAB5DE),
            kitty_ear: rgb(0xE38BB5),
            kitty_eye: rgb(0x24273A),
        },
        ThemeId::Mocha => Palette {
            is_dark: true,
            crust: rgb(0x11111B),
            mantle: rgb(0x181825),
            base: rgb(0x1E1E2E),
            surface0: rgb(0x313244),
            surface1: rgb(0x45475A),
            surface2: rgb(0x585B70),
            overlay0: rgb(0x6C7086),
            subtext0: rgb(0xA6ADC8),
            subtext1: rgb(0xBAC2DE),
            text: rgb(0xCDD6F4),
            pink: rgb(0xF5C2E7),
            mauve: rgb(0xCBA6F7),
            blue: rgb(0x89B4FA),
            lavender: rgb(0xB4BEFE),
            teal: rgb(0x94E2D5),
            green: rgb(0xA6E3A1),
            yellow: rgb(0xF9E2AF),
            peach: rgb(0xFAB387),
            red: rgb(0xF38BA8),
            kitty_top: rgb(0xFCE2F3),
            kitty_bot: rgb(0xE8B0DB),
            kitty_ear: rgb(0xE38BB5),
            kitty_eye: rgb(0x1E1E2E),
        },
        ThemeId::Latte => Palette {
            is_dark: false,
            crust: rgb(0xDCE0E8),
            mantle: rgb(0xE6E9EF),
            base: rgb(0xEFF1F5),
            surface0: rgb(0xCCD0DA),
            surface1: rgb(0xBCC0CC),
            surface2: rgb(0xACB0BE),
            overlay0: rgb(0x8C8FA1),
            subtext0: rgb(0x6C6F85),
            subtext1: rgb(0x5C5F77),
            text: rgb(0x4C4F69),
            pink: rgb(0xEA76CB),
            mauve: rgb(0x8839EF),
            blue: rgb(0x1E66F5),
            lavender: rgb(0x7287FD),
            teal: rgb(0x179299),
            green: rgb(0x40A02B),
            yellow: rgb(0xDF8E1D),
            peach: rgb(0xFE640B),
            red: rgb(0xD20F39),
            kitty_top: rgb(0xFFE4F5),
            kitty_bot: rgb(0xF4B4DE),
            kitty_ear: rgb(0xE577B8),
            kitty_eye: rgb(0x4C4F69),
        },
        ThemeId::Tokyo => Palette {
            is_dark: true,
            crust: rgb(0x101016),
            mantle: rgb(0x16161E),
            base: rgb(0x1A1B26),
            surface0: rgb(0x24283B),
            surface1: rgb(0x363D59),
            surface2: rgb(0x414868),
            overlay0: rgb(0x565F89),
            subtext0: rgb(0x9AA5CE),
            subtext1: rgb(0xA9B1D6),
            text: rgb(0xC0CAF5),
            pink: rgb(0xF7768E),
            mauve: rgb(0xBB9AF7),
            blue: rgb(0x7AA2F7),
            lavender: rgb(0x9ECE6A),
            teal: rgb(0x73DACA),
            green: rgb(0x9ECE6A),
            yellow: rgb(0xE0AF68),
            peach: rgb(0xFF9E64),
            red: rgb(0xF7768E),
            kitty_top: rgb(0xFFD6E0),
            kitty_bot: rgb(0xE8A0BF),
            kitty_ear: rgb(0xD96C8C),
            kitty_eye: rgb(0x1A1B26),
        },
        ThemeId::Nord => Palette {
            is_dark: true,
            crust: rgb(0x20242D),
            mantle: rgb(0x272C36),
            base: rgb(0x2E3440),
            surface0: rgb(0x3B4252),
            surface1: rgb(0x434C5E),
            surface2: rgb(0x4C566A),
            overlay0: rgb(0x67738B),
            subtext0: rgb(0xB2BCD0),
            subtext1: rgb(0xD8DEE9),
            text: rgb(0xECEFF4),
            pink: rgb(0x88C0D0),
            mauve: rgb(0xB48EAD),
            blue: rgb(0x81A1C1),
            lavender: rgb(0x8FBCBB),
            teal: rgb(0x8FBCBB),
            green: rgb(0xA3BE8C),
            yellow: rgb(0xEBCB8B),
            peach: rgb(0xD08770),
            red: rgb(0xBF616A),
            kitty_top: rgb(0xE6F4F8),
            kitty_bot: rgb(0xB8DAE6),
            kitty_ear: rgb(0xB48EAD),
            kitty_eye: rgb(0x2E3440),
        },
        ThemeId::Gruvbox => Palette {
            is_dark: true,
            crust: rgb(0x17191A),
            mantle: rgb(0x1D2021),
            base: rgb(0x282828),
            surface0: rgb(0x3C3836),
            surface1: rgb(0x504945),
            surface2: rgb(0x665C54),
            overlay0: rgb(0x7C6F64),
            subtext0: rgb(0xBDAE93),
            subtext1: rgb(0xD5C4A1),
            text: rgb(0xEBDBB2),
            pink: rgb(0xFE8019),
            mauve: rgb(0xD3869B),
            blue: rgb(0x83A598),
            lavender: rgb(0x8EC07C),
            teal: rgb(0x8EC07C),
            green: rgb(0xB8BB26),
            yellow: rgb(0xFABD2F),
            peach: rgb(0xFE8019),
            red: rgb(0xFB4934),
            kitty_top: rgb(0xFBF1C7),
            kitty_bot: rgb(0xE8C39E),
            kitty_ear: rgb(0xD3869B),
            kitty_eye: rgb(0x282828),
        },
        ThemeId::MonoDark => Palette {
            is_dark: true,
            crust: rgb(0x0B0C0E),
            mantle: rgb(0x111216),
            base: rgb(0x15171B),
            surface0: rgb(0x1E2026),
            surface1: rgb(0x282B33),
            surface2: rgb(0x363A45),
            overlay0: rgb(0x5A5F6D),
            subtext0: rgb(0x8E929E),
            subtext1: rgb(0xB8BCC7),
            text: rgb(0xF4F4F6),
            pink: rgb(0xF4F4F6),
            mauve: rgb(0xB4B8C4),
            blue: rgb(0xD4D4D8),
            lavender: rgb(0xA1A5B2),
            teal: rgb(0x8E93A0),
            green: rgb(0x4ADE80),
            yellow: rgb(0xFACC15),
            peach: rgb(0xFB923C),
            red: rgb(0xF87171),
            kitty_top: rgb(0xF4F4F6),
            kitty_bot: rgb(0xC4C7D0),
            kitty_ear: rgb(0x9CA0AC),
            kitty_eye: rgb(0x15171B),
        },
        ThemeId::PaperLight => Palette {
            is_dark: false,
            crust: rgb(0xEAEAE6),
            mantle: rgb(0xF5F5F3),
            base: rgb(0xFFFFFF),
            surface0: rgb(0xF0F0EE),
            surface1: rgb(0xE4E4E7),
            surface2: rgb(0xD4D4D8),
            overlay0: rgb(0xA1A1AA),
            subtext0: rgb(0x71717A),
            subtext1: rgb(0x52525B),
            text: rgb(0x18181B),
            pink: rgb(0x18181B),
            mauve: rgb(0x52525B),
            blue: rgb(0x3F3F46),
            lavender: rgb(0x71717A),
            teal: rgb(0x71717A),
            green: rgb(0x16A34A),
            yellow: rgb(0xCA8A04),
            peach: rgb(0xEA580C),
            red: rgb(0xDC2626),
            kitty_top: rgb(0xF4F4F5),
            kitty_bot: rgb(0xD4D4D8),
            kitty_ear: rgb(0xA1A1AA),
            kitty_eye: rgb(0x18181B),
        },
    }
}

/// Returns a copy of `c` with its alpha channel replaced by `a` (unmultiplied sRGBA).
#[inline]
pub fn with_alpha(c: Color32, a: u8) -> Color32 {
    let [r, g, b, _] = c.to_srgba_unmultiplied();
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

/// Configures `egui::Visuals` to match the active palette (dark or light).
pub fn apply_egui_visuals(ctx: &egui::Context, p: &Palette) {
    let mut v = if p.is_dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };

    v.dark_mode = p.is_dark;
    v.override_text_color = Some(p.text);
    v.panel_fill = p.base;
    v.window_fill = p.mantle;
    v.window_stroke = Stroke::new(1.0_f32, with_alpha(p.mauve, if p.is_dark { 170 } else { 155 }));
    v.window_corner_radius = CornerRadius::same(8);
    v.menu_corner_radius = CornerRadius::same(8);
    v.faint_bg_color = p.surface0;
    v.extreme_bg_color = p.crust;
    v.code_bg_color = p.surface0;
    v.hyperlink_color = p.blue;
    v.warn_fg_color = p.peach;
    v.error_fg_color = p.red;
    v.slider_trailing_fill = true;

    v.selection.bg_fill = with_alpha(p.mauve, if p.is_dark { 115 } else { 80 });
    v.selection.stroke = Stroke::new(1.0_f32, p.pink);

    v.window_shadow = Shadow::NONE;
    v.popup_shadow = Shadow {
        offset: [0, 4],
        blur: 12,
        spread: 0,
        color: Color32::from_black_alpha(if p.is_dark { 110 } else { 28 }),
    };

    // Noninteractive (labels, separators, card frames)
    v.widgets.noninteractive.bg_fill = p.mantle;
    v.widgets.noninteractive.weak_bg_fill = p.mantle;
    v.widgets.noninteractive.bg_stroke =
        Stroke::new(1.0_f32, with_alpha(p.surface2, if p.is_dark { 145 } else { 195 }));
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
    v.widgets.noninteractive.corner_radius = CornerRadius::same(6);

    // Inactive buttons, menus, sliders
    v.widgets.inactive.bg_fill = p.surface0;
    v.widgets.inactive.weak_bg_fill = with_alpha(p.mantle, if p.is_dark { 195 } else { 235 });
    v.widgets.inactive.bg_stroke =
        Stroke::new(1.0_f32, with_alpha(p.surface2, if p.is_dark { 140 } else { 185 }));
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.subtext1);
    v.widgets.inactive.corner_radius = CornerRadius::same(6);

    // Hovered widgets
    v.widgets.hovered.bg_fill = p.surface1;
    v.widgets.hovered.weak_bg_fill = p.surface0;
    v.widgets.hovered.bg_stroke =
        Stroke::new(1.0_f32, with_alpha(p.mauve, if p.is_dark { 190 } else { 165 }));
    v.widgets.hovered.fg_stroke = Stroke::new(1.2_f32, p.pink);
    v.widgets.hovered.corner_radius = CornerRadius::same(6);
    v.widgets.hovered.expansion = 0.5;

    // Active / pressed widgets & slider handles
    v.widgets.active.bg_fill = with_alpha(p.pink, if p.is_dark { 48 } else { 36 });
    v.widgets.active.weak_bg_fill = p.surface1;
    v.widgets.active.bg_stroke = Stroke::new(1.2_f32, p.pink);
    v.widgets.active.fg_stroke = Stroke::new(1.5_f32, p.pink);
    v.widgets.active.corner_radius = CornerRadius::same(6);
    v.widgets.active.expansion = 0.5;

    // Open popups / combo boxes
    v.widgets.open.bg_fill = p.surface0;
    v.widgets.open.weak_bg_fill = p.surface0;
    v.widgets.open.bg_stroke = Stroke::new(1.0_f32, p.mauve);
    v.widgets.open.fg_stroke = Stroke::new(1.0_f32, p.pink);
    v.widgets.open.corner_radius = CornerRadius::same(6);

    ctx.set_visuals(v);
}

#[inline]
pub fn temp_color(temp_c: Option<f32>, p: &Palette) -> Color32 {
    match temp_c {
        None => p.subtext0,
        Some(t) if t >= 84.0 => p.red,
        Some(t) if t >= 72.0 => p.peach,
        Some(t) if t >= 62.0 => p.yellow,
        Some(_) => p.green,
    }
}

#[inline]
pub fn load_color(pct: f32, default: Color32, p: &Palette) -> Color32 {
    if pct >= 88.0 {
        p.red
    } else if pct >= 70.0 {
        p.peach
    } else {
        default
    }
}

#[inline]
pub fn thread_color(pct: f32, is_p: bool, p: &Palette) -> Color32 {
    if pct >= 85.0 {
        p.red
    } else if pct >= 68.0 {
        p.peach
    } else if is_p {
        p.pink
    } else {
        p.blue
    }
}

pub fn format_net_rate(bytes_per_sec: f64) -> String {
    let bps = if bytes_per_sec.is_finite() && bytes_per_sec > 0.0 {
        bytes_per_sec
    } else {
        0.0
    };
    let kb = bps / 1024.0;
    if kb >= 1024.0 {
        let mb = kb / 1024.0;
        if mb >= 100.0 {
            format!("{mb:.0}M/s")
        } else {
            format!("{mb:.1}M/s")
        }
    } else {
        format!("{kb:.0}K/s")
    }
}

pub fn format_disk_rate(bytes_per_sec: f64) -> String {
    let bps = if bytes_per_sec.is_finite() && bytes_per_sec > 0.0 {
        bytes_per_sec
    } else {
        0.0
    };
    let mb = bps / (1024.0 * 1024.0);
    if mb >= 100.0 {
        format!("{mb:.0}M/s")
    } else if mb >= 0.1 {
        format!("{mb:.1}M/s")
    } else {
        let kb = bps / 1024.0;
        if kb >= 1.0 {
            format!("{kb:.0}K/s")
        } else {
            "0M/s".to_string()
        }
    }
}

pub fn format_uptime(sec: u64) -> String {
    let days = sec / 86_400;
    let rem = sec % 86_400;
    let h = rem / 3_600;
    let rem = rem % 3_600;
    let m = rem / 60;
    let s = rem % 60;
    if days > 0 {
        format!("{days}d {h:02}:{m:02}:{s:02}")
    } else {
        format!("{h:02}:{m:02}:{s:02}")
    }
}
