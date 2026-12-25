<p align="center">
  <img src="assets/perflite_cat.png" alt="PerfLite Cat Icon" width="104" />
</p>

<h1 align="center">PerfLite-RS</h1>

<p align="center">
  Native Windows 11 single-executable performance monitor built with Rust &amp; <code>eframe::egui</code>.<br/>
  14 Switchable UI Modes (4 Pro Minimal Dense + 4 Ultra-Minimal + 6 Classic Dashboards) · 8 Curated Themes · Live Bilingual (中文 / English) · Zero Console Window
</p>

---

## Highlights / 特性亮点

- **Single Portable `.exe` & Low Footprint / 单文件极简占用**：Written in pure Rust with OpenGL (`glow`) + on-demand repainting, zero Python runtime overhead, and no console window in release builds.
- **Zero-Chrome Minimalist UX / 极简零干扰交互**：
  - Minimalist modes (G–N) auto-hide the titlebar by default for clean edge-to-edge telemetry; hovering reveals a sleek 22px floating micro-toolbar (`[‹] [Mode ▾] [›] [⚙] [—] [×]`).
  - **Right-click anywhere** inside the window to open a fast context menu with 1-click mode chips, favorite theme swatches, quick scale presets (`80%`–`140%`), and instant toggles.
  - **Free 8-Edge/Corner Vector Resize & Per-Mode Scale Memory / 八向自由缩放与分模式记忆**：Drag any edge or corner (`65%`–`180%`, double-click bottom-right grip to reset `100%`), use `Ctrl+Scroll` or `Ctrl+`/`Ctrl-`/`Ctrl+0`, or pick a scale in Settings / Context Menu / System Tray — each of the 14 modes remembers its own crisp vector scale in `config.json`.
  - Scroll the mouse wheel over the Mode pill to glide smoothly across all 14 modes, with smart left / top-center / right screen anchoring and non-intrusive shortcut toasts.
- **14 Switchable UI Modes / 十四套差异化 UI 一键切换**：

| Key | Code | Mode | Style | Summary |
| :-: | :-: | :--- | :--- | :--- |
| `F1` | **K** | **Spec Sheet (`spec`)** | Pro Minimal Dense | Architectural single-column spec sheet with 1px hairlines, 32-thread bar strip, dual GPU, 3-segment RAM, Disk/Net split, and sortable Top-5 processes. |
| `F2` | **L** | **Observability Ledger (`ledger`)** | Pro Minimal Dense | Low-profile wide console (700px) with 4-cell KPI ledger, synced 3-series trend curve, 32-thread strip, and sortable Top-6 process list. |
| `F3` | **M** | **Precision Rail (`rail`)** | Pro Minimal Dense | Slim 280px vertical edge rail packing CPU, GPU, RAM, NVMe, Net, and sortable Top-4 processes into 6 crisp hairline bands. |
| `F4` | **N** | **Clean TTY (`tty`)** | Pro Minimal Dense | Modern monospace grid with pixel-aligned horizontal meter columns and sortable 5-row PID process table — zero CRT clutter. |
| `7` | **G** | **Zen Ribbon (`ribbon`)** | Ultra-Minimal | Ultra-slim single-line bar with micro-bars, expandable 1-line detail strip, and Nano Badge (`M`). |
| `8` | **H** | **Swiss Grid (`swiss`)** | Ultra-Minimal | Editorial 2×2 hairline grid inspired by Braun / Swiss typography with crisp tabular figures. |
| `9` | **I** | **Zen Rings (`rings`)** | Ultra-Minimal | Pure geometric 3-ring concentric AA arc canvas (CPU / GPU / RAM) with thermal status center. |
| `0` | **J** | **Calm Pulse (`pulse`)** | Ultra-Minimal | Airy focusable sparkline card — click CPU / GPU / RAM tabs to spotlight primary + ghost curves. |
| `1` | **A** | **Side Dock (`dock`)** | Classic | Full-featured sidebar with P/E hybrid thread heatmap / wave, dual GPU, 3-segment RAM, NVMe, top processes, and Mini mode. |
| `2` | **B** | **Orbital Pixel-CRT (`orbital`)** | Classic | Retro terminal cockpit with reactive ASCII cat, toggleable CRT scanlines, block histograms, and PID table. |
| `3` | **C** | **StatusBar + Drawer (`drawer`)** | Classic | Compact status strip with expandable 4-tab deep panel (Overview / CPU Threads / GPU & Thermal / Procs & I/O). |
| `4` | **D** | **Neon Arc Gauges (`gauges`)** | Classic | 4 smooth 240° gradient radial dials (CPU / GPU / VRAM / RAM) + synchronized trend chart + NVMe / Net / Top-3 pods. |
| `5` | **E** | **Tactical Game HUD (`hud`)** | Classic | High-contrast corner overlay or horizontal top strip (`M`), pairing cleanly with Click-Through. |
| `6` | **F** | **Kitty Dynamic Island (`island`)** | Classic | Animated chibi kitty reacting to CPU/GPU load and thermals — click to pet for floating hearts (`♥`). |

- **8 Curated Color Themes / 8 套配色主题热切换**：
  - **Monochrome Minimalist**：`Mono Dark` (纯黑极简 obsidian) and `Paper Light` (纸白极简 warm editorial paper)
  - **Classic Curated**：Catppuccin Macchiato (default), Catppuccin Mocha, Catppuccin Latte (Light), Tokyo Night, Nord Frost, and Gruvbox Warm
- **Real Hardware Telemetry Without Admin / 零管理员权限全量采集**：
  - Hybrid P-Core / E-Core topology via `GetLogicalProcessorInformationEx` + dynamic clocks, thermals, context switches, and interrupts via Win32 PDH.
  - Runtime-loaded NVIDIA NVML (`nvml.dll`) for dGPU utilization, VRAM, temperature, power, clocks, encoder/decoder, and P-State, plus iGPU & per-process GPU via PDH.
  - Active/Standby/Modified/Commit RAM (`GetPerformanceInfo`), physical disk IOPS & latency, virtual/VPN NIC filtering, TCP ping, and battery telemetry (`CallNtPowerInformation`).
- **Native Windows 11 Framing & Tray / 原生窗口体验**：Win11 DWM rounded corners & subtle adaptive borders, OS-level drag, left/center/right edge snapping, 65%–100% opacity / 100% solid GPU mode, Click-Through overlay, and `config.json` persistence.

---

## Build & Run / 编译与运行

Requires Rust (Edition 2021) on Windows 10 / 11:

```powershell
# Release build (single portable exe, no console window)
cargo build --release

# Run the compiled executable
.\target\release\perflite-rs.exe
```

### CLI Options / 启动参数

```powershell
# Pro Minimal Dense modes (zero-chrome hover header by default, full hardware telemetry)
perflite-rs.exe --mode spec      # K: Spec Sheet
perflite-rs.exe --mode ledger    # L: Observability Ledger
perflite-rs.exe --mode rail      # M: Precision Rail
perflite-rs.exe --mode tty       # N: Clean TTY

# Ultra-Minimal modes (zero-chrome hover header by default)
perflite-rs.exe --mode ribbon    # G: Zen Ribbon (add --ribbon-compact or --ribbon-detail)
perflite-rs.exe --mode swiss     # H: Swiss Grid
perflite-rs.exe --mode rings     # I: Zen Rings
perflite-rs.exe --mode pulse     # J: Calm Pulse

# Classic dashboards
perflite-rs.exe --mode dock      # A: Side Dock
perflite-rs.exe --mode orbital   # B: Orbital Pixel-CRT
perflite-rs.exe --mode drawer    # C: StatusBar + Drawer
perflite-rs.exe --mode gauges    # D: Neon Arc Gauges
perflite-rs.exe --mode hud       # E: Tactical HUD
perflite-rs.exe --mode island    # F: Kitty Dynamic Island

# Combine mode, language (zh|en), theme, and scale (0.65..=1.80)
# Themes: macchiato|mocha|latte|tokyo|nord|gruvbox|mono_dark|paper_light
perflite-rs.exe --mode spec --theme mono_dark --lang zh --scale 1.15
perflite-rs.exe --mode ledger --theme macchiato --lang zh
perflite-rs.exe --mode tty --theme nord --lang en
perflite-rs.exe --mode swiss --theme paper_light --lang en --scale 0.85
```

---

## Keyboard Shortcuts & Interactions / 快捷键与交互

| Input | Action |
| :--- | :--- |
| `Tab` / `]` | Next UI mode / 下一个 UI 模式 |
| `Shift+Tab` / `[` | Previous UI mode / 上一个 UI 模式 |
| `F1` – `F4` | Jump directly to Pro Minimal Dense Modes K–N (`F1` Spec, `F2` Ledger, `F3` Rail, `F4` TTY) |
| `7` – `0` | Jump directly to Ultra-Minimal Modes G–J (`7` Ribbon, `8` Swiss, `9` Rings, `0` Pulse) |
| `1` – `6` | Jump directly to Classic Modes A–F (`1` Dock … `6` Island) |
| `K` / `Shift+K` | Next / Previous color theme (8 themes) / 切换配色主题 |
| `H` | Toggle Hover-Only Minimal Header vs. Pinned Titlebar / 切换极简悬停顶栏 |
| `M` | Toggle compact/expanded state (Ribbon Nano / Dock Mini / Drawer / HUD Strip / Island) |
| `L` | Toggle Chinese / English / 实时切换中英文 |
| `T` | Toggle Always on Top / 置顶开关 |
| `Space` | Pause / Resume telemetry sampling / 暂停或恢复采样 |
| `Esc` | Close open menu/popup, or hide to System Tray / 关闭弹窗或隐藏至托盘 |
| `Ctrl` + `+` / `=` | Scale active mode up +5% (`65%`–`180%`) / 放大当前模式 +5% |
| `Ctrl` + `-` | Scale active mode down -5% (`65%`–`180%`) / 缩小当前模式 -5% |
| `Ctrl` + `0` | Reset active mode scale to `100%` / 还原当前模式 100% 缩放 |
| `Ctrl` + **Mouse Wheel** | Smoothly zoom active mode (`±5%`) / 滚轮自由缩放当前模式 |
| **Drag Any Edge / Corner** | Aspect-locked 8-direction free vector resize (double-click bottom-right grip to reset `100%`) |
| **Right-Click Anywhere** | Open quick context menu (1-click modes, favorite themes, `80%`–`140%` scale chips, toggles, hide/quit) |
| **Mouse Wheel on Mode Pill** | Smoothly step previous / next UI mode |

---

## Project Layout / 目录结构

```text
perflite-rs/
├── Cargo.toml
├── assets/
│   └── perflite_cat.png    # Embedded window & system tray icon
└── src/
    ├── main.rs             # Entry point, CLI parsing, embedded icon & viewport setup
    ├── app.rs              # Frameless shell, hover micro-toolbar, context menu, popups, tray
    ├── config.rs           # Persistent config.json loader/saver (backward-compatible)
    ├── telemetry.rs        # Background hardware sampling engine & TCP ping
    ├── win_native.rs       # Win32 DWM, PDH, NVML, battery, hybrid CPU topology
    ├── theme.rs            # 8 color palettes (incl. Mono Dark & Paper Light) & formatters
    ├── i18n.rs             # Bilingual Chinese / English string catalog
    ├── widgets.rs          # Custom egui vector charts, AA rings, minimal wave, kitty & table
    └── modes/              # 14 switchable UI modes (spec..tty, ribbon..pulse, dock..island)
```

---

## License

MIT
