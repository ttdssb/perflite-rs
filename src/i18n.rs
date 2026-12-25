//! Lightweight bilingual (Chinese / English) localization for PerfLite.

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    #[default]
    Zh,
    En,
}

impl Lang {
    pub fn toggle(self) -> Self {
        match self {
            Lang::Zh => Lang::En,
            Lang::En => Lang::Zh,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Lang::Zh => "zh",
            Lang::En => "en",
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Self {
        if s.trim().to_ascii_lowercase().starts_with("en") {
            Lang::En
        } else {
            Lang::Zh
        }
    }
}

pub fn tr(lang: Lang, key: &str) -> &'static str {
    let pair: (&'static str, &'static str) = match key {
        // Mode labels
        "mode.dock" => ("A 侧栏", "A Dock"),
        "mode.orbital" => ("B 太空站", "B Orbital"),
        "mode.drawer" => ("C 状态条", "C Drawer"),
        "mode.gauges" => ("D 仪表盘", "D Gauges"),
        "mode.hud" => ("E 战术HUD", "E HUD"),
        "mode.island" => ("F 灵动岛", "F Island"),
        "mode.ribbon" => ("G 极简微条", "G Ribbon"),
        "mode.swiss" => ("H 瑞士排版", "H Swiss"),
        "mode.rings" => ("I 同心圆环", "I Rings"),
        "mode.pulse" => ("J 留白曲线", "J Pulse"),
        "mode.spec" => ("K 规格表", "K Spec"),
        "mode.ledger" => ("L 极简横台", "L Ledger"),
        "mode.rail" => ("M 极简纵尺", "M Rail"),
        "mode.tty" => ("N 极简终端", "N TTY"),

        "mode.group.minimal" => ("轻极简 (7–0)", "Ultra-Minimal (7–0)"),
        "mode.group.pro_minimal" => (
            "专业极简 · 高密度 (F1–F4)",
            "Pro Minimal · Dense (F1–F4)",
        ),
        "mode.group.classic" => ("丰富仪表 (1–6)", "Full Dashboards (1–6)"),

        "mode.menu.dock" => (
            "1 · 方案 A · Macchiato 全能侧栏",
            "1 · Mode A · Macchiato Side Dock",
        ),
        "mode.menu.orbital" => (
            "2 · 方案 B · 太空站像素终端台",
            "2 · Mode B · Orbital Pixel-CRT",
        ),
        "mode.menu.drawer" => (
            "3 · 方案 C · VS Code 状态条 + 抽屉",
            "3 · Mode C · StatusBar + Drawer",
        ),
        "mode.menu.gauges" => (
            "4 · 方案 D · 霓虹环形仪表舱",
            "4 · Mode D · Neon Arc Gauges",
        ),
        "mode.menu.hud" => (
            "5 · 方案 E · 游戏战术角标 HUD",
            "5 · Mode E · Tactical Game HUD",
        ),
        "mode.menu.island" => (
            "6 · 方案 F · 萌猫灵动岛",
            "6 · Mode F · Kitty Dynamic Island",
        ),
        "mode.menu.ribbon" => (
            "G · 极简微条 (单行胶囊)",
            "G · Zen Ribbon (Single Bar)",
        ),
        "mode.menu.swiss" => (
            "H · 瑞士排版 (2×2 网格)",
            "H · Swiss Grid (Editorial)",
        ),
        "mode.menu.rings" => (
            "I · 同心圆环 (纯几何三环)",
            "I · Zen Rings (Concentric)",
        ),
        "mode.menu.pulse" => (
            "J · 留白曲线 (可切焦点波形)",
            "J · Calm Pulse (Minimal Wave)",
        ),
        "mode.menu.spec" => (
            "K · 极简规格表 (全量细线单列)",
            "K · Spec Sheet (Full Flat Sheet)",
        ),
        "mode.menu.ledger" => (
            "L · 极简横台 (宽屏曲线+进程)",
            "L · Observability Ledger (Wide)",
        ),
        "mode.menu.rail" => (
            "M · 极简纵尺 (280px 窄边全量)",
            "M · Precision Rail (Slim 280px)",
        ),
        "mode.menu.tty" => (
            "N · 极简终端表 (等宽对齐槽)",
            "N · Clean TTY (Monospace Grid)",
        ),

        // Main titlebar & tooltips
        "tip.cycle" => (
            "一键循环切换 10 套 UI (Tab)",
            "Cycle all 10 UI modes (Tab)",
        ),
        "tip.mode_menu" => ("选择 UI 风格 (快捷键 1–0)", "Choose UI mode (Keys 1–0)"),
        "tip.prev_mode" => (
            "上一个模式 (Shift+Tab / [)",
            "Previous Mode (Shift+Tab / [)",
        ),
        "tip.next_mode" => ("下一个模式 (Tab / ])", "Next Mode (Tab / ])"),
        "tip.auto_hide" => ("切换悬停极简顶栏 (H)", "Toggle Hover-Only Header (H)"),
        "tip.theme_quick" => ("点击切换主题 (K)", "Cycle Theme (K)"),
        "tip.mini" => ("折叠/展开侧栏微条 (快捷键 M)", "Toggle mini strip (Key M)"),
        "tip.lang" => ("切换中 / 英文界面 (快捷键 L)", "Switch EN / 中文 (Key L)"),
        "tip.pin" => ("置顶开关 (快捷键 T)", "Toggle Always on Top (Key T)"),
        "tip.settings" => (
            "透明度、采样与穿透设置",
            "Opacity, refresh & overlay settings",
        ),
        "tip.hide" => ("隐藏到系统托盘 (Esc)", "Hide to System Tray (Esc)"),
        "tip.close" => ("退出程序", "Quit PerfLite"),
        "tip.resize_grip" => (
            "拖拽边角自由缩放 · 双击还原 100%",
            "Drag corner/edge to resize · Double-click to reset 100%",
        ),
        "btn.mini" => ("微条", "Mini"),
        "btn.expand" => ("展开", "Full"),
        "btn.lang" => ("EN", "中"),
        "title.paused" => ("PerfLite (已暂停)", "PerfLite (Paused)"),

        // Tray & Settings menu
        "menu.cycle" => (
            "⇄ 循环切换 UI 模式 (Ctrl+Tab)",
            "⇄ Cycle UI Mode (Ctrl+Tab)",
        ),
        "menu.auto_hide_header" => ("极简无顶栏 (悬停显示)  H", "Minimal Hover Header  H"),
        "menu.compact_toggle" => ("切换紧凑/展开  M", "Toggle Compact/Expand  M"),
        "menu.quick_theme" => ("切换下一套主题  K", "Next Color Theme  K"),
        "menu.topmost" => ("窗口置顶 (Always on Top)", "Always on Top"),
        "menu.click_through" => ("鼠标穿透 (Click-Through)", "Click-Through Overlay"),
        "menu.click_through_hint" => (
            "鼠标穿透 (在托盘右键取消)",
            "Click-Through (uncheck in Tray)",
        ),
        "menu.pause" => ("暂停采样", "Pause Sampling"),
        "menu.resume" => ("恢复采样", "Resume Sampling"),
        "menu.show_hide" => ("显示 / 隐藏窗口", "Show / Hide Window"),
        "menu.quit" => ("退出 PerfLite", "Quit PerfLite"),
        "menu.opacity" => ("背景透明度", "Opacity"),
        "menu.scale" => ("窗口缩放", "Window Scale"),
        "menu.scale_sub" => ("窗口缩放 (Ctrl+滚轮)", "Window Scale (Ctrl+Wheel)"),
        "menu.scale_reset" => ("还原 100%", "Reset 100%"),
        "menu.reset_all_scales" => ("重置全部模式缩放", "Reset All Mode Scales"),
        "menu.rate" => ("采样间隔", "Refresh Rate"),
        "menu.rate.500" => ("0.5 秒 (高频)", "0.5s (Fast)"),
        "menu.rate.1000" => ("1.0 秒 (推荐)", "1.0s (Balanced)"),
        "menu.rate.2000" => ("2.0 秒 (省电)", "2.0s (Eco)"),
        "menu.opaque" => (
            "100% 纯硬件零透明 (极速防掉帧)",
            "100% Solid GPU Mode (Max FPS)",
        ),
        "menu.language" => ("语言 / Language", "Language / 语言"),
        "menu.lang.zh" => ("简体中文", "简体中文 (Chinese)"),
        "menu.lang.en" => ("English", "English"),
        "menu.theme" => ("配色主题 (快捷键 K)", "Color Theme (Key K)"),
        "theme.macchiato" => ("Catppuccin Macchiato (樱花紫)", "Catppuccin Macchiato"),
        "theme.mocha" => ("Catppuccin Mocha (深邃摩卡)", "Catppuccin Mocha"),
        "theme.latte" => (
            "Catppuccin Latte (奶油浅色)",
            "Catppuccin Latte (Light)",
        ),
        "theme.tokyo" => ("Tokyo Night (东京霓虹夜)", "Tokyo Night"),
        "theme.nord" => ("Nord Frost (北欧极光蓝)", "Nord Frost"),
        "theme.gruvbox" => ("Gruvbox Warm (复古暖棕)", "Gruvbox Warm"),
        "theme.mono_dark" => ("纯黑极简", "Mono Dark"),
        "theme.paper_light" => ("纸白极简", "Paper Light"),
        "theme.short.macchiato" => ("Macchiato", "Macchiato"),
        "theme.short.mocha" => ("Mocha", "Mocha"),
        "theme.short.latte" => ("Latte 浅", "Latte"),
        "theme.short.tokyo" => ("Tokyo", "Tokyo"),
        "theme.short.nord" => ("Nord 霜蓝", "Nord"),
        "theme.short.gruvbox" => ("Gruvbox", "Gruvbox"),
        "theme.short.mono_dark" => ("纯黑极简", "Mono Dark"),
        "theme.short.paper_light" => ("纸白极简", "Paper"),
        "tip.theme" => ("切换配色主题 (快捷键 K)", "Switch Color Theme (Key K)"),
        "menu.reset_pos" => ("重置窗口位置到右上角", "Reset Position to Top-Right"),
        "notify.ct_title" => (
            "PerfLite 已开启鼠标穿透",
            "PerfLite Click-Through Enabled",
        ),
        "notify.ct_body" => (
            "点击将穿透到桌面/游戏，如需恢复请在右下角托盘图标右键取消勾选。",
            "Mouse clicks now pass through. Right-click the tray icon to disable.",
        ),

        // Shortcut / Action Toasts
        "toast.header_auto" => ("极简顶栏：悬停显示", "Minimal Header: Hover"),
        "toast.header_pinned" => ("常驻顶栏：已固定", "Header: Always Visible"),
        "toast.topmost_on" => ("窗口已置顶", "Always on Top: ON"),
        "toast.topmost_off" => ("已取消置顶", "Always on Top: OFF"),
        "toast.paused" => ("已暂停刷新", "Telemetry Paused"),
        "toast.resumed" => ("已恢复刷新", "Telemetry Resumed"),
        "toast.click_through_on" => (
            "鼠标穿透已开启（托盘关闭）",
            "Click-Through ON (Use Tray)",
        ),
        "toast.click_through_off" => ("鼠标穿透已关闭", "Click-Through OFF"),
        "toast.scale_reset" => ("缩放已还原 100%", "Scale reset to 100%"),
        "toast.scales_all_reset" => ("已重置全部模式缩放", "All mode scales reset"),

        // Minimalist Modes G / H / I / J
        "ribbon.detail_tip" => ("展开/收起单行详情", "Toggle Detail Strip"),
        "ribbon.nano_tip" => ("切换超迷你角标 (M)", "Toggle Nano Badge (M)"),
        "rings.calm" => ("CALM", "CALM"),
        "rings.warm" => ("WARM", "WARM"),
        "rings.hot" => ("HOT", "HOT"),

        // Shared Process Table & Kitty
        "proc.title" => ("进程排行", "Processes"),
        "proc.title_counts" => (
            "进程排行 ({procs} 进程 · {threads} 线程)",
            "Procs ({procs} · {threads}T)",
        ),
        "proc.col.name" => ("进程名称", "PROCESS"),
        "proc.col.mem" => ("内存", "MEM"),
        "proc.col.disk" => ("磁盘", "DISK"),
        "kitty.tip" => (
            "点我摸摸小猫 (=^･ω･^=)",
            "Click to pet the kitty (=^･ω･^=)",
        ),

        // Mode A: Dock
        "dock.tile.ctx" => ("上下文切换", "Ctx Sw/s"),
        "dock.tile.irq" => ("硬件中断", "IRQs/s"),
        "dock.threads_init" => (
            "32 线程混合热力条 (粉=P核 / 蓝=E核)",
            "Thread Heatmap (Pink=P / Blue=E)",
        ),
        "dock.threads_pe" => (
            "{n} 线程热力条 (P均{p:.0f}% / E均{e:.0f}%)",
            "{n}T Heatmap (P:{p:.0f}% / E:{e:.0f}%)",
        ),
        "dock.threads_all" => ("{n} 线程实时热力条", "{n}T Live Heatmap"),
        "dock.btn.wave" => ("切曲线", "Wave"),
        "dock.btn.threads" => ("切线程", "Cores"),
        "dock.vram" => ("显存 VRAM", "VRAM"),
        "dock.tile.gclk" => ("核心频率", "Core Clk"),
        "dock.tile.mclk" => ("显存频率", "Mem Clk"),
        "dock.tile.enc" => ("编/解码", "Enc/Dec"),
        "dock.tile.pstate" => ("性能状态", "P-State"),
        "dock.igpu_title" => ("● 集成显卡", "● Integrated GPU"),
        "dock.shared" => ("共享 {gb:.2f} GB", "Shared {gb:.2f} GB"),
        "dock.ram_title" => ("● 内存 & 虚拟内存", "● Memory & Swap"),
        "dock.ram_detail" => (
            "活跃 {used:.1f}G · 缓存 {stby:.1f}G · 提交 {com:.1f}G · 分页 {swap:.1f}G",
            "Use {used:.1f}G · Stby {stby:.1f}G · Com {com:.1f}G · Swap {swap:.1f}G",
        ),
        "dock.disk_title" => ("NVMe 磁盘", "NVMe SSD"),
        "dock.net_foot" => (
            "累计 {rx:.1f}G/{tx:.1f}G · TCP {tcp}",
            "Tot {rx:.1f}G/{tx:.1f}G · TCP {tcp}",
        ),

        // Mode B: Orbital
        "orb.crt_on" => ("CRT 扫描线: 开", "CRT Scan: ON"),
        "orb.crt_off" => ("CRT 扫描线: 关", "CRT Scan: OFF"),

        // Mode C: Drawer
        "drw.collapse" => ("收起抽屉 ▴", "Collapse ▴"),
        "drw.expand" => ("展开抽屉 ▾", "Expand ▾"),
        "drw.tab.0" => ("全量总览", "Overview"),
        "drw.tab.1" => ("CPU 32线程", "CPU Threads"),
        "drw.tab.2" => ("双显卡与散热", "GPU / Thermal"),
        "drw.tab.3" => ("进程与 I/O", "Procs / I/O"),
        "drw.uptime" => (
            "{host} · 运行 {up} · {procs} 进程 · {threads} 线程",
            "{host} · Up {up} · {procs} procs · {threads} thr",
        ),
        "drw.kpi.gpu" => ("独立显卡", "Discrete GPU"),
        "drw.kpi.ram" => ("内存 RAM", "Memory RAM"),
        "drw.kpi.ssd" => ("NVMe 磁盘", "NVMe Disk"),
        "drw.kpi.net" => ("网络 Wi-Fi", "Network"),
        "drw.kpi.sys" => ("电池与系统", "Power & Sys"),
        "drw.chart_title" => ("同步实时负载曲线", "Synchronized Load Curves"),
        "drw.ram_sub" => (
            "缓存 {stby:.1f}G · 提交 {com:.1f}G",
            "Stby {stby:.1f}G · Com {com:.1f}G",
        ),
        "drw.bat" => ("电池", "BAT"),
        "drw.procs_unit" => ("{n} 进程", "{n} procs"),
        "drw.sys_sub" => (
            "句柄 {h:.1f}k · 线程 {t}",
            "Handles {h:.1f}k · Thr {t}",
        ),
        "drw.c.clk" => ("P/E 核心频率", "P/E Core Clocks"),
        "drw.c.temp" => ("CPU 温度", "CPU Temp"),
        "drw.c.ctx" => ("上下文切换", "Ctx Switches"),
        "drw.c.irq" => ("硬件中断", "Interrupts"),
        "drw.c.hdr_pe" => (
            "{cpu} · {n} 线程 (P核均 {p:.0f}% / E核均 {e:.0f}%)",
            "{cpu} · {n} Threads (P-Avg {p:.0f}% / E-Avg {e:.0f}%)",
        ),
        "drw.c.hdr_all" => (
            "{cpu} · {n} 线程实时占用",
            "{cpu} · {n} Logical Threads",
        ),
        "drw.g.title1" => ("独立显卡 · {name}", "dGPU · {name}"),
        "drw.g.k0" => ("核心 / 显存控制器", "Core / Mem Ctrl"),
        "drw.g.k1" => ("显存占用 VRAM", "VRAM Usage"),
        "drw.g.k2" => ("核心 / 显存频率", "Core / Mem Clock"),
        "drw.g.k3" => ("GPU 温度 / 功耗", "GPU Temp / Power"),
        "drw.g.k4" => ("编码 / 解码引擎", "Video Enc / Dec"),
        "drw.g.title2" => ("核显与散热供电", "iGPU & Power/Thermal"),
        "drw.g.r0" => ("集成显卡占用", "iGPU Utilization"),
        "drw.g.r1" => ("共享显存占用", "Shared GPU Mem"),
        "drw.g.r2" => ("CPU 热区温度", "CPU Thermal Zone"),
        "drw.g.r3" => ("电池电量与状态", "Battery Status"),
        "drw.g.r4" => ("性能状态 P-State", "GPU P-State"),
        "drw.g.ac" => ("交流供电", "AC Power"),
        "drw.g.disch" => ("放电 {w:.1f}W", "Discharging {w:.1f}W"),
        "drw.g.nobat" => ("台式机 / 无电池", "Desktop / No Battery"),
        "drw.g.temp_chart" => (
            "实时温度曲线 (30°C – 100°C)",
            "Live Thermal Curves (30°C – 100°C)",
        ),
        "drw.p.top6" => (
            "高占用进程实时排行 (Top 6)",
            "Top Resource Processes (Top 6)",
        ),
        "drw.p.disk_t" => ("磁盘分区与 I/O", "Partitions & Disk I/O"),
        "drw.p.net_t" => ("网络与套接字", "Network & Sockets"),
        "drw.p.nopart" => ("无可用分区", "No partitions"),
        "drw.p.disk_io" => (
            "活跃 {act:.0f}% · R {r} ({ri} IOPS) · W {w} ({wi} IOPS) · {lat:.1f}ms",
            "Act {act:.0f}% · R {r} ({ri} IOPS) · W {w} ({wi} IOPS) · {lat:.1f}ms",
        ),
        "drw.p.net_tot_ping" => (
            "累计 ↓{rx:.2f}G ↑{tx:.2f}G · TCP {tcp} / UDP {udp} · Ping {ping:.0f}ms",
            "Tot ↓{rx:.2f}G ↑{tx:.2f}G · TCP {tcp} / UDP {udp} · Ping {ping:.0f}ms",
        ),
        "drw.p.net_tot" => (
            "累计 ↓{rx:.2f}G ↑{tx:.2f}G · TCP {tcp} / UDP {udp}",
            "Tot ↓{rx:.2f}G ↑{tx:.2f}G · TCP {tcp} / UDP {udp}",
        ),

        // Mode D: Gauges
        "gauges.trend" => ("实时核心趋势", "Live Telemetry Trend"),
        "gauges.disk" => ("● NVMe 磁盘", "● NVMe Storage"),
        "gauges.disk_sub" => (
            "活跃 {act:.0f}% · {lat:.1f}ms · {iops} IOPS",
            "Act {act:.0f}% · {lat:.1f}ms · {iops} IOPS",
        ),
        "gauges.net_tot" => ("累计 ↓{rx:.1f}G ↑{tx:.1f}G", "Tot ↓{rx:.1f}G ↑{tx:.1f}G"),
        "gauges.top3" => ("● Top 3 热点进程", "● Top 3 Processes"),
        "gauges.foot" => ("运行 {up} · {procs} 进程", "Up {up} · {procs} procs"),
        "gauges.ram_foot" => (
            "缓存 {stby:.1f}G · 提交 {com:.0f}G",
            "Stby {stby:.1f}G · Com {com:.0f}G",
        ),
        "gauges.shared" => ("共享 {gb:.1f}G", "Shared {gb:.1f}G"),

        // Mode E: Tactical HUD
        "hud.to_horiz" => ("切横条", "Strip"),
        "hud.to_vert" => ("切竖版", "Corner"),
        "hud.ram2" => (
            "缓存 {stby:.1f}G · 提交 {com:.0f}G",
            "Stby {stby:.1f}G · Com {com:.0f}G",
        ),
        "hud.shared" => ("共享显存 {gb:.2f} GB", "Shared VRAM {gb:.2f} GB"),

        // Mode F: Kitty Dynamic Island
        "isl.init" => ("小猫正在巡逻系统状态…", "Kitty patrolling system vitals..."),
        "isl.tip_exp" => (
            "展开/收起灵动岛详情 (快捷键 M)",
            "Expand/collapse island (Key M)",
        ),
        "isl.curve" => ("核心活力曲线", "Core Activity Curve"),
        "isl.ram" => ("内存", "RAM"),
        "isl.vram" => ("显存", "VRAM"),
        "isl.top3" => ("最忙的 3 个小进程", "Top 3 Busy Processes"),
        "isl.shared" => ("共享 {gb:.2f} GB", "Shared {gb:.2f} GB"),
        "isl.mood.hot" => (
            "有点烫啦 ({temp}) · 注意散热哦!",
            "Getting toasty ({temp}) · Watch temps!",
        ),
        "isl.mood.gpu" => (
            "显卡火力全开 ({pct:.0f}%) · 冲鸭!",
            "GPU full throttle ({pct:.0f}%) · Go!",
        ),
        "isl.mood.cpu" => (
            "核心狂奔中 ({pct:.0f}%) · 努力干活!",
            "Cores sprinting ({pct:.0f}%) · Busy!",
        ),
        "isl.mood.idle" => (
            "惬意摸鱼中 · 核心凉爽 {temp}",
            "Cozy idle · Cool {temp}",
        ),
        "isl.mood.active" => (
            "轻快运转中 · {ghz:.1f} GHz",
            "Cruising smoothly · {ghz:.1f} GHz",
        ),
        "isl.pet.0" => ("喵呜~ 谢谢摸头 ♥", "Meow~ Thanks for the pets ♥"),
        "isl.pet.1" => ("呼噜呼噜… 运行顺滑 ♥", "Purr~ Running silky smooth ♥"),
        "isl.pet.2" => ("贴贴！状态一切正常 ♥", "Snuggle! All systems nominal ♥"),
        "isl.pet.3" => ("已经摸了 {n} 次啦 ♥", "Petted {n} times already ♥"),

        _ => ("", ""),
    };

    match lang {
        Lang::Zh => pair.0,
        Lang::En => pair.1,
    }
}
