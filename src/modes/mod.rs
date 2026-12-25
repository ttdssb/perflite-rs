pub mod dock;
pub mod drawer;
pub mod gauges;
pub mod hud;
pub mod island;
pub mod ledger;
pub mod orbital;
pub mod pulse;
pub mod rail;
pub mod ribbon;
pub mod rings;
pub mod spec;
pub mod swiss;
pub mod tty;

use crate::widgets::SortBy;

#[derive(
    Copy,
    Clone,
    Debug,
    Default,
    PartialEq,
    Eq,
    Hash,
    serde::Serialize,
    serde::Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum UiMode {
    #[default]
    Dock,
    Orbital,
    Drawer,
    Gauges,
    Hud,
    Island,
    Ribbon,
    Swiss,
    Rings,
    Pulse,
    Spec,
    Ledger,
    Rail,
    Tty,
}

impl UiMode {
    pub const ALL: [UiMode; 14] = [
        UiMode::Dock,
        UiMode::Orbital,
        UiMode::Drawer,
        UiMode::Gauges,
        UiMode::Hud,
        UiMode::Island,
        UiMode::Ribbon,
        UiMode::Swiss,
        UiMode::Rings,
        UiMode::Pulse,
        UiMode::Spec,
        UiMode::Ledger,
        UiMode::Rail,
        UiMode::Tty,
    ];

    pub const PRO_MINIMAL: [UiMode; 4] = [
        UiMode::Spec,
        UiMode::Ledger,
        UiMode::Rail,
        UiMode::Tty,
    ];

    pub const CLASSIC: [UiMode; 6] = [
        UiMode::Dock,
        UiMode::Orbital,
        UiMode::Drawer,
        UiMode::Gauges,
        UiMode::Hud,
        UiMode::Island,
    ];

    pub const MINIMAL: [UiMode; 4] = [
        UiMode::Ribbon,
        UiMode::Swiss,
        UiMode::Rings,
        UiMode::Pulse,
    ];

    pub fn is_minimal(self) -> bool {
        matches!(
            self,
            UiMode::Ribbon
                | UiMode::Swiss
                | UiMode::Rings
                | UiMode::Pulse
                | UiMode::Spec
                | UiMode::Ledger
                | UiMode::Rail
                | UiMode::Tty
        )
    }

    pub fn as_str(self) -> &'static str {
        match self {
            UiMode::Dock => "dock",
            UiMode::Orbital => "orbital",
            UiMode::Drawer => "drawer",
            UiMode::Gauges => "gauges",
            UiMode::Hud => "hud",
            UiMode::Island => "island",
            UiMode::Ribbon => "ribbon",
            UiMode::Swiss => "swiss",
            UiMode::Rings => "rings",
            UiMode::Pulse => "pulse",
            UiMode::Spec => "spec",
            UiMode::Ledger => "ledger",
            UiMode::Rail => "rail",
            UiMode::Tty => "tty",
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "dock" | "a" | "1" => UiMode::Dock,
            "orbital" | "b" | "2" => UiMode::Orbital,
            "drawer" | "c" | "3" => UiMode::Drawer,
            "gauges" | "d" | "4" => UiMode::Gauges,
            "hud" | "e" | "5" => UiMode::Hud,
            "island" | "f" | "6" => UiMode::Island,
            "ribbon" | "g" | "7" => UiMode::Ribbon,
            "swiss" | "h" | "8" => UiMode::Swiss,
            "rings" | "i" | "9" => UiMode::Rings,
            "pulse" | "j" | "0" => UiMode::Pulse,
            "spec" | "k" | "f1" => UiMode::Spec,
            "ledger" | "l" | "f2" => UiMode::Ledger,
            "rail" | "m" | "f3" => UiMode::Rail,
            "tty" | "n" | "f4" => UiMode::Tty,
            _ => UiMode::Dock,
        }
    }

    pub fn next(self) -> Self {
        match self {
            UiMode::Dock => UiMode::Orbital,
            UiMode::Orbital => UiMode::Drawer,
            UiMode::Drawer => UiMode::Gauges,
            UiMode::Gauges => UiMode::Hud,
            UiMode::Hud => UiMode::Island,
            UiMode::Island => UiMode::Ribbon,
            UiMode::Ribbon => UiMode::Swiss,
            UiMode::Swiss => UiMode::Rings,
            UiMode::Rings => UiMode::Pulse,
            UiMode::Pulse => UiMode::Spec,
            UiMode::Spec => UiMode::Ledger,
            UiMode::Ledger => UiMode::Rail,
            UiMode::Rail => UiMode::Tty,
            UiMode::Tty => UiMode::Dock,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            UiMode::Dock => UiMode::Tty,
            UiMode::Orbital => UiMode::Dock,
            UiMode::Drawer => UiMode::Orbital,
            UiMode::Gauges => UiMode::Drawer,
            UiMode::Hud => UiMode::Gauges,
            UiMode::Island => UiMode::Hud,
            UiMode::Ribbon => UiMode::Island,
            UiMode::Swiss => UiMode::Ribbon,
            UiMode::Rings => UiMode::Swiss,
            UiMode::Pulse => UiMode::Rings,
            UiMode::Spec => UiMode::Pulse,
            UiMode::Ledger => UiMode::Spec,
            UiMode::Rail => UiMode::Ledger,
            UiMode::Tty => UiMode::Rail,
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            UiMode::Dock => "A",
            UiMode::Orbital => "B",
            UiMode::Drawer => "C",
            UiMode::Gauges => "D",
            UiMode::Hud => "E",
            UiMode::Island => "F",
            UiMode::Ribbon => "G",
            UiMode::Swiss => "H",
            UiMode::Rings => "I",
            UiMode::Pulse => "J",
            UiMode::Spec => "K",
            UiMode::Ledger => "L",
            UiMode::Rail => "M",
            UiMode::Tty => "N",
        }
    }

    pub fn label_key(self) -> &'static str {
        match self {
            UiMode::Dock => "mode.dock",
            UiMode::Orbital => "mode.orbital",
            UiMode::Drawer => "mode.drawer",
            UiMode::Gauges => "mode.gauges",
            UiMode::Hud => "mode.hud",
            UiMode::Island => "mode.island",
            UiMode::Ribbon => "mode.ribbon",
            UiMode::Swiss => "mode.swiss",
            UiMode::Rings => "mode.rings",
            UiMode::Pulse => "mode.pulse",
            UiMode::Spec => "mode.spec",
            UiMode::Ledger => "mode.ledger",
            UiMode::Rail => "mode.rail",
            UiMode::Tty => "mode.tty",
        }
    }

    pub fn menu_key(self) -> &'static str {
        match self {
            UiMode::Dock => "mode.menu.dock",
            UiMode::Orbital => "mode.menu.orbital",
            UiMode::Drawer => "mode.menu.drawer",
            UiMode::Gauges => "mode.menu.gauges",
            UiMode::Hud => "mode.menu.hud",
            UiMode::Island => "mode.menu.island",
            UiMode::Ribbon => "mode.menu.ribbon",
            UiMode::Swiss => "mode.menu.swiss",
            UiMode::Rings => "mode.menu.rings",
            UiMode::Pulse => "mode.menu.pulse",
            UiMode::Spec => "mode.menu.spec",
            UiMode::Ledger => "mode.menu.ledger",
            UiMode::Rail => "mode.menu.rail",
            UiMode::Tty => "mode.menu.tty",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ModeState {
    pub dock_mini: bool,
    pub dock_cpu_wave: bool,
    pub orbital_crt: bool,
    pub drawer_open: bool,
    pub drawer_tab: usize,
    pub hud_horizontal: bool,
    pub island_expanded: bool,
    pub kitty_pet_ticks: u32,
    pub kitty_pet_count: u32,
    pub sort_by: SortBy,
    pub anim_phase: u32,
    pub ribbon_compact: bool,
    pub ribbon_detail: bool,
    pub pulse_focus: u8,
}

impl Default for ModeState {
    fn default() -> Self {
        Self {
            dock_mini: false,
            dock_cpu_wave: false,
            orbital_crt: true,
            drawer_open: true,
            drawer_tab: 0,
            hud_horizontal: false,
            island_expanded: true,
            kitty_pet_ticks: 0,
            kitty_pet_count: 0,
            sort_by: SortBy::Cpu,
            anim_phase: 0,
            ribbon_compact: false,
            ribbon_detail: false,
            pulse_focus: 0,
        }
    }
}
