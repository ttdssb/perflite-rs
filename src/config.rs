//! Persistent JSON configuration stored alongside the executable (with CWD fallback).

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::i18n::Lang;
use crate::modes::UiMode;
use crate::theme::ThemeId;
use crate::widgets::SortBy;

pub const MIN_SCALE: f32 = 0.65;
pub const MAX_SCALE: f32 = 1.80;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub mode: UiMode,
    pub lang: Lang,
    pub theme: ThemeId,
    pub alpha: f32,
    pub topmost: bool,
    pub interval_ms: u64,
    pub sort_by: SortBy,
    pub dock_mini: bool,
    pub drawer_open: bool,
    pub hud_horizontal: bool,
    pub island_expanded: bool,
    pub ribbon_compact: bool,
    pub ribbon_detail: bool,
    pub pulse_focus: u8,
    /// `None` = Smart Default (auto-hide hover overlay for minimalist modes G/H/I/J,
    /// pinned titlebar for classic A-F); `Some(true)` forces minimal hover overlay on all
    /// modes; `Some(false)` pins the titlebar on all modes.
    pub auto_hide_header: Option<bool>,
    pub x: Option<f32>,
    pub y: Option<f32>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub mode_scales: BTreeMap<String, f32>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            mode: UiMode::Dock,
            lang: Lang::Zh,
            theme: ThemeId::Macchiato,
            alpha: 0.92,
            topmost: true,
            interval_ms: 1000,
            sort_by: SortBy::Cpu,
            dock_mini: false,
            drawer_open: true,
            hud_horizontal: false,
            island_expanded: true,
            ribbon_compact: false,
            ribbon_detail: false,
            pulse_focus: 0,
            auto_hide_header: None,
            x: None,
            y: None,
            mode_scales: BTreeMap::new(),
        }
    }
}

impl AppConfig {
    /// Preferred path next to the executable.
    fn exe_config_path() -> Option<PathBuf> {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|dir| dir.join("config.json")))
    }

    /// Fallback path in the current working directory.
    fn cwd_config_path() -> PathBuf {
        PathBuf::from("config.json")
    }

    /// Load configuration from `config.json` next to the executable, falling back to CWD.
    pub fn load() -> Self {
        let mut candidates = Vec::with_capacity(2);
        if let Some(p) = Self::exe_config_path() {
            candidates.push(p);
        }
        candidates.push(Self::cwd_config_path());

        for path in candidates {
            if let Ok(raw) = fs::read_to_string(&path) {
                if let Ok(mut cfg) = serde_json::from_str::<Self>(&raw) {
                    cfg.sanitize();
                    return cfg;
                }
            }
        }
        Self::default()
    }

    /// Persist configuration to `config.json` next to the executable (with CWD fallback).
    pub fn save(&self) {
        let mut clean = self.clone();
        clean.sanitize();
        let Ok(json) = serde_json::to_string_pretty(&clean) else {
            return;
        };

        if let Some(path) = Self::exe_config_path() {
            if fs::write(&path, &json).is_ok() {
                return;
            }
        }
        let _ = fs::write(Self::cwd_config_path(), json);
    }

    /// Return the sanitized window scale for `mode` in `MIN_SCALE..=MAX_SCALE` (default `1.0`).
    pub fn scale_for(&self, mode: UiMode) -> f32 {
        self.mode_scales
            .get(mode.as_str())
            .copied()
            .filter(|v| v.is_finite())
            .map(|v| (v.clamp(MIN_SCALE, MAX_SCALE) * 100.0).round() / 100.0)
            .unwrap_or(1.0)
    }

    /// Persist a sanitized scale for `mode`; values within `0.005` of `1.0` are removed to keep `config.json` clean.
    pub fn set_scale_for(&mut self, mode: UiMode, scale: f32) {
        if !scale.is_finite() {
            self.mode_scales.remove(mode.as_str());
            return;
        }
        let s = (scale.clamp(MIN_SCALE, MAX_SCALE) * 100.0).round() / 100.0;
        if (s - 1.0).abs() < 0.005 {
            self.mode_scales.remove(mode.as_str());
        } else {
            self.mode_scales.insert(mode.as_str().to_owned(), s);
        }
    }

    fn sanitize(&mut self) {
        if !self.alpha.is_finite() {
            self.alpha = 0.92;
        }
        self.alpha = (self.alpha.clamp(0.65, 1.0) * 100.0).round() / 100.0;
        self.interval_ms = match self.interval_ms {
            500 | 1000 | 2000 => self.interval_ms,
            _ => 1000,
        };
        if self.pulse_focus > 2 {
            self.pulse_focus = 0;
        }
        if let Some(x) = self.x {
            if !x.is_finite() {
                self.x = None;
            }
        }
        if let Some(y) = self.y {
            if !y.is_finite() {
                self.y = None;
            }
        }
        self.mode_scales.retain(|_, v| {
            if !v.is_finite() {
                return false;
            }
            let s = (v.clamp(MIN_SCALE, MAX_SCALE) * 100.0).round() / 100.0;
            if (s - 1.0).abs() < 0.005 {
                false
            } else {
                *v = s;
                true
            }
        });
    }
}
