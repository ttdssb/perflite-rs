//! Native Windows 11 APIs: DWM frame styling, opacity, click-through, CPU registry/hybrid topology,
//! Performance Info, Battery State, Network Adapter/Socket info, PDH counters, and dynamic NVML.

#![allow(non_snake_case)]

use std::collections::HashMap;
use std::ffi::{c_void, CStr};
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{
    FreeLibrary, ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS, HMODULE, HWND, NO_ERROR, POINT, RECT,
};
use windows_sys::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE,
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
};
use windows_sys::Win32::NetworkManagement::IpHelper::{
    FreeMibTable, GetIfTable2, GetTcp6Table, GetTcpTable, GetUdp6Table, GetUdpTable,
    MIB_IF_ROW2, MIB_IF_TABLE2,
};
use windows_sys::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
    PdhGetFormattedCounterValue, PdhOpenQueryW, PDH_FMT_COUNTERVALUE, PDH_FMT_COUNTERVALUE_ITEM_W,
    PDH_FMT_DOUBLE, PDH_MORE_DATA,
};
use windows_sys::Win32::System::Power::{
    CallNtPowerInformation, SystemBatteryState, SYSTEM_BATTERY_STATE,
};
use windows_sys::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ, REG_DWORD,
    REG_SZ,
};
use windows_sys::Win32::System::SystemInformation::{
    GetLogicalProcessorInformationEx, GetTickCount64, RelationProcessorCore, GROUP_AFFINITY,
    SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetWindowLongPtrW, GetWindowRect, SetLayeredWindowAttributes, SetWindowLongPtrW,
    SetWindowPos, GWL_EXSTYLE, HWND_NOTOPMOST, HWND_TOPMOST, LWA_ALPHA, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SWP_NOZORDER, WS_EX_LAYERED, WS_EX_TRANSPARENT,
};

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn wide_slice_to_string(slice: &[u16]) -> String {
    let len = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
    String::from_utf16_lossy(&slice[..len])
}

unsafe fn wide_ptr_to_string(ptr: *const u16) -> String {
    if ptr.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    while *ptr.add(len) != 0 {
        len += 1;
    }
    let slice = std::slice::from_raw_parts(ptr, len);
    String::from_utf16_lossy(slice)
}

// ---------------------------------------------------------------------------
// Win32 Window Helpers (Win11 DWM Frame / Opacity / Click-Through / Topmost)
// ---------------------------------------------------------------------------

/// Apply official Windows 11 hardware-accelerated DWM dark mode, rounded corners, and border tint.
pub fn apply_win11_native_frame(hwnd: isize, border_rgb: [u8; 3], dark: bool) {
    if hwnd == 0 {
        return;
    }
    let hwnd = hwnd as HWND;
    unsafe {
        let v_dark: i32 = if dark { 1 } else { 0 };
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            &v_dark as *const i32 as *const c_void,
            size_of::<i32>() as u32,
        );

        let pref: i32 = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE as u32,
            &pref as *const i32 as *const c_void,
            size_of::<i32>() as u32,
        );

        let [r, g, b] = border_rgb;
        // Win32 COLORREF is 0x00BBGGRR
        let colorref: u32 = ((b as u32) << 16) | ((g as u32) << 8) | (r as u32);
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR as u32,
            &colorref as *const u32 as *const c_void,
            size_of::<u32>() as u32,
        );
    }
}

/// Toggle WS_EX_TRANSPARENT so mouse clicks pass right through to desktop/games.
pub fn set_click_through(hwnd: isize, enabled: bool) {
    if hwnd == 0 {
        return;
    }
    let hwnd = hwnd as HWND;
    unsafe {
        let mut style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let had_layered = (style & (WS_EX_LAYERED as isize)) != 0;
        if enabled {
            style |= (WS_EX_LAYERED | WS_EX_TRANSPARENT) as isize;
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style);
            if !had_layered {
                // Ensure newly-layered window stays visible at 100% alpha until opacity adjusts it.
                let _ = SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
            }
        } else {
            style &= !(WS_EX_TRANSPARENT as isize);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style);
        }
    }
}

/// Set native layered window opacity (`0.1..=1.0`).
/// Clears `WS_EX_LAYERED` when `alpha >= 0.995` (unless click-through is active) for solid GPU perf.
pub fn set_window_opacity(hwnd: isize, alpha: f32) {
    if hwnd == 0 {
        return;
    }
    let hwnd = hwnd as HWND;
    unsafe {
        let mut style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let is_click_through = (style & (WS_EX_TRANSPARENT as isize)) != 0;
        let has_layered = (style & (WS_EX_LAYERED as isize)) != 0;

        if alpha >= 0.995 {
            if !is_click_through {
                if has_layered {
                    style &= !(WS_EX_LAYERED as isize);
                    SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style);
                }
            } else {
                if !has_layered {
                    style |= WS_EX_LAYERED as isize;
                    SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style);
                }
                let _ = SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
            }
        } else {
            if !has_layered {
                style |= WS_EX_LAYERED as isize;
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style);
            }
            let byte_alpha = (alpha.clamp(0.1, 1.0) * 255.0).round() as u8;
            let _ = SetLayeredWindowAttributes(hwnd, 0, byte_alpha, LWA_ALPHA);
        }
    }
}

/// Toggle always-on-top Z-order without activating or moving the window.
pub fn set_window_topmost(hwnd: isize, topmost: bool) {
    if hwnd == 0 {
        return;
    }
    let hwnd = hwnd as HWND;
    let insert_after = if topmost { HWND_TOPMOST } else { HWND_NOTOPMOST };
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            insert_after,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

/// Query the current physical screen cursor coordinates via `GetCursorPos`.
pub fn get_cursor_pos_phys() -> Option<(i32, i32)> {
    unsafe {
        let mut pt: POINT = zeroed();
        if GetCursorPos(&mut pt) != 0 {
            Some((pt.x, pt.y))
        } else {
            None
        }
    }
}

/// Query the window's physical bounding rectangle `(left, top, right, bottom)` via `GetWindowRect`.
pub fn get_window_rect_phys(hwnd: isize) -> Option<(i32, i32, i32, i32)> {
    if hwnd == 0 {
        return None;
    }
    let hwnd = hwnd as HWND;
    unsafe {
        let mut rect: RECT = zeroed();
        if GetWindowRect(hwnd, &mut rect) != 0 {
            Some((rect.left, rect.top, rect.right, rect.bottom))
        } else {
            None
        }
    }
}

/// Move and resize a window atomically in physical screen pixels without changing Z-order or focus.
pub fn set_window_pos_phys(hwnd: isize, x: i32, y: i32, w: i32, h: i32) {
    if hwnd == 0 || w <= 0 || h <= 0 {
        return;
    }
    let hwnd = hwnd as HWND;
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            null_mut(),
            x,
            y,
            w,
            h,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

/// System uptime in whole seconds via `GetTickCount64`.
pub fn get_uptime_sec() -> u64 {
    unsafe { GetTickCount64() / 1000 }
}

// ---------------------------------------------------------------------------
// CPU Registry Info, Shortening & Hybrid P/E-Core Topology Detection
// ---------------------------------------------------------------------------

/// Return `(cpu_brand_name, base_ghz)` from Windows registry in <0.2ms.
pub fn get_cpu_registry_info() -> (String, f32) {
    let mut name = String::from("CPU");
    let mut base_ghz = 2.4_f32;

    let subkey = to_wide(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0");
    let mut hkey: HKEY = null_mut();
    unsafe {
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, subkey.as_ptr(), 0, KEY_READ, &mut hkey)
            != ERROR_SUCCESS
        {
            return (name, base_ghz);
        }

        // Query ProcessorNameString
        let val_name = to_wide("ProcessorNameString");
        let mut reg_type: u32 = 0;
        let mut byte_len: u32 = 0;
        if RegQueryValueExW(
            hkey,
            val_name.as_ptr(),
            null(),
            &mut reg_type,
            null_mut(),
            &mut byte_len,
        ) == ERROR_SUCCESS
            && reg_type == REG_SZ
            && byte_len >= 2
        {
            let mut buf = vec![0u16; (byte_len as usize).div_ceil(2)];
            if RegQueryValueExW(
                hkey,
                val_name.as_ptr(),
                null(),
                &mut reg_type,
                buf.as_mut_ptr() as *mut u8,
                &mut byte_len,
            ) == ERROR_SUCCESS
            {
                let raw = wide_slice_to_string(&buf);
                let cleaned = raw.split_whitespace().collect::<Vec<_>>().join(" ");
                if !cleaned.is_empty() {
                    name = cleaned;
                }
            }
        }

        // Query ~MHz
        let mhz_name = to_wide("~MHz");
        let mut mhz: u32 = 0;
        let mut mhz_type: u32 = 0;
        let mut mhz_len: u32 = size_of::<u32>() as u32;
        if RegQueryValueExW(
            hkey,
            mhz_name.as_ptr(),
            null(),
            &mut mhz_type,
            &mut mhz as *mut u32 as *mut u8,
            &mut mhz_len,
        ) == ERROR_SUCCESS
            && mhz_type == REG_DWORD
            && mhz > 0
        {
            base_ghz = mhz as f32 / 1000.0;
        }

        let _ = RegCloseKey(hkey);
    }

    (name, base_ghz)
}

/// Produce a compact CPU brand string for tight headers.
pub fn shorten_cpu_name(full: &str) -> String {
    let mut s = full.to_string();
    for token in [
        "Intel(R) Core(TM)",
        "Intel(R)",
        "Core(TM)",
        "Processor",
        "(R)",
        "(TM)",
    ] {
        s = s.replace(token, "");
    }
    let collapsed = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.contains("i9-")
        || collapsed.contains("i7-")
        || collapsed.contains("i5-")
        || collapsed.contains("Ultra")
    {
        return collapsed;
    }
    if collapsed.chars().count() > 28 {
        collapsed.chars().take(28).collect()
    } else {
        collapsed
    }
}

/// Return a `Vec<bool>` of length `logical_count` where `true` = P-Core thread, `false` = E-Core thread.
/// Uses `GetLogicalProcessorInformationEx(RelationProcessorCore)` EfficiencyClass.
pub fn detect_hybrid_thread_flags(logical_count: usize) -> Vec<bool> {
    let mut flags = vec![true; logical_count];
    if logical_count == 0 {
        return flags;
    }

    unsafe {
        let mut buf_len: u32 = 0;
        let _ = GetLogicalProcessorInformationEx(RelationProcessorCore, null_mut(), &mut buf_len);
        if buf_len == 0 {
            return flags;
        }

        let mut buf = vec![0u8; buf_len as usize];
        let ok = GetLogicalProcessorInformationEx(
            RelationProcessorCore,
            buf.as_mut_ptr() as *mut SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX,
            &mut buf_len,
        );
        if ok == 0 {
            return flags;
        }

        let valid_len = (buf_len as usize).min(buf.len());
        let mut offset = 0usize;
        let mut eff_classes: Vec<(u8, Vec<usize>)> = Vec::new();
        let ga_size = size_of::<GROUP_AFFINITY>();

        // Layout of SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX for RelationProcessorCore:
        //   0..4: Relationship (i32)
        //   4..8: Size (u32)
        //   8:    Flags (u8)
        //   9:    EfficiencyClass (u8)
        //  10..30: Reserved ([u8; 20])
        //  30..32: GroupCount (u16)
        //  32..:   GroupMask ([GROUP_AFFINITY; GroupCount])
        while offset + 32 <= valid_len {
            let relationship =
                i32::from_le_bytes(buf[offset..offset + 4].try_into().unwrap_or([0; 4]));
            let size =
                u32::from_le_bytes(buf[offset + 4..offset + 8].try_into().unwrap_or([0; 4]))
                    as usize;
            if size < 32 || offset + size > valid_len {
                break;
            }

            if relationship == RelationProcessorCore {
                let eff_class = buf[offset + 9];
                let group_count =
                    u16::from_le_bytes([buf[offset + 30], buf[offset + 31]]) as usize;
                let mut tids = Vec::new();
                let mut g_off = offset + 32;

                for _ in 0..group_count {
                    if g_off + ga_size > offset + size {
                        break;
                    }
                    let ga = std::ptr::read_unaligned(
                        buf.as_ptr().add(g_off) as *const GROUP_AFFINITY,
                    );
                    let mask = ga.Mask as u64;
                    let base_id = (ga.Group as usize) * 64;
                    for bit in 0..64 {
                        if (mask & (1u64 << bit)) != 0 {
                            let tid = base_id + bit;
                            if tid < logical_count {
                                tids.push(tid);
                            }
                        }
                    }
                    g_off += ga_size;
                }
                eff_classes.push((eff_class, tids));
            }
            offset += size;
        }

        if let (Some(&max_eff), Some(&min_eff)) = (
            eff_classes.iter().map(|(e, _)| e).max(),
            eff_classes.iter().map(|(e, _)| e).min(),
        ) {
            if max_eff > min_eff {
                for (ec, tids) in eff_classes {
                    let is_p = ec == max_eff;
                    for tid in tids {
                        flags[tid] = is_p;
                    }
                }
            }
        }
    }

    flags
}

// ---------------------------------------------------------------------------
// Win32 Performance Info & Battery State
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct PerfInfoSnapshot {
    pub commit_total_gb: f32,
    pub commit_limit_gb: f32,
    pub system_cache_gb: f32,
    pub handle_count: u32,
    pub process_count: u32,
    pub thread_count: u32,
}

pub fn get_performance_info() -> PerfInfoSnapshot {
    unsafe {
        let mut info: PERFORMANCE_INFORMATION = zeroed();
        info.cb = size_of::<PERFORMANCE_INFORMATION>() as u32;
        if GetPerformanceInfo(&mut info, info.cb) != 0 {
            let ps = info.PageSize as f64;
            let gb = 1024.0_f64 * 1024.0 * 1024.0;
            return PerfInfoSnapshot {
                commit_total_gb: ((info.CommitTotal as f64 * ps) / gb) as f32,
                commit_limit_gb: ((info.CommitLimit as f64 * ps) / gb) as f32,
                system_cache_gb: ((info.SystemCache as f64 * ps) / gb) as f32,
                handle_count: info.HandleCount,
                process_count: info.ProcessCount,
                thread_count: info.ThreadCount,
            };
        }
    }
    PerfInfoSnapshot::default()
}

#[derive(Clone, Debug, Default)]
pub struct BatteryState {
    pub present: bool,
    pub ac_online: bool,
    pub charging: bool,
    pub discharging: bool,
    pub percent: f32,
    pub rate_w: f32,
}

pub fn get_battery_state() -> BatteryState {
    unsafe {
        let mut st: SYSTEM_BATTERY_STATE = zeroed();
        let status = CallNtPowerInformation(
            SystemBatteryState,
            null(),
            0,
            &mut st as *mut SYSTEM_BATTERY_STATE as *mut c_void,
            size_of::<SYSTEM_BATTERY_STATE>() as u32,
        );
        if status == 0 && st.BatteryPresent != 0 {
            let pct = if st.MaxCapacity > 0 {
                (st.RemainingCapacity as f32 / st.MaxCapacity as f32) * 100.0
            } else {
                100.0
            };
            // Rate is signed milliwatts stored in a u32 field
            let abs_mw = (st.Rate as i32).unsigned_abs();
            let rate_w = if abs_mw < 300_000 {
                abs_mw as f32 / 1000.0
            } else {
                0.0
            };
            return BatteryState {
                present: true,
                ac_online: st.AcOnLine != 0,
                charging: st.Charging != 0,
                discharging: st.Discharging != 0,
                percent: pct.clamp(0.0, 100.0),
                rate_w,
            };
        }
    }
    BatteryState {
        present: false,
        ac_online: true,
        charging: false,
        discharging: false,
        percent: 100.0,
        rate_w: 0.0,
    }
}

// ---------------------------------------------------------------------------
// Native Windows Network Adapters (GetIfTable2) & Socket Counts (IPHelper)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct NetAdapterInfo {
    pub alias: String,
    pub description: String,
    pub is_up: bool,
    pub is_hardware: bool,
    pub if_type: u32,
    pub link_mbps: u32,
    pub in_octets: u64,
    pub out_octets: u64,
}

pub fn get_network_adapters() -> Vec<NetAdapterInfo> {
    let mut out = Vec::new();
    unsafe {
        let mut table: *mut MIB_IF_TABLE2 = null_mut();
        if GetIfTable2(&mut table) != NO_ERROR || table.is_null() {
            return out;
        }
        let count = (*table).NumEntries as usize;
        let rows_ptr = (*table).Table.as_ptr();
        for i in 0..count {
            let row: &MIB_IF_ROW2 = &*rows_ptr.add(i);
            if row.OperStatus != IfOperStatusUp {
                continue;
            }
            let alias = wide_slice_to_string(&row.Alias);
            let description = wide_slice_to_string(&row.Description);
            let is_up = true;
            // Bit 0 of InterfaceAndOperStatusFlags is HardwareInterface
            let is_hardware = (row.InterfaceAndOperStatusFlags._bitfield & 0x01) != 0;
            let raw_bps = if row.TransmitLinkSpeed > 0 && row.TransmitLinkSpeed != u64::MAX {
                row.TransmitLinkSpeed
            } else if row.ReceiveLinkSpeed > 0 && row.ReceiveLinkSpeed != u64::MAX {
                row.ReceiveLinkSpeed
            } else {
                0
            };
            let link_mbps = (raw_bps / 1_000_000).min(u32::MAX as u64) as u32;

            out.push(NetAdapterInfo {
                alias,
                description,
                is_up,
                is_hardware,
                if_type: row.Type,
                link_mbps,
                in_octets: row.InOctets,
                out_octets: row.OutOctets,
            });
        }
        FreeMibTable(table as *const c_void);
    }
    out
}

/// Return `(tcp_connections, udp_endpoints)` across IPv4 and IPv6 in <0.2ms.
pub fn get_tcp_udp_counts() -> (u32, u32) {
    let tcp4 = query_iphelper_table_count(|buf, size| unsafe {
        GetTcpTable(buf as *mut _, size, 0)
    });
    let tcp6 = query_iphelper_table_count(|buf, size| unsafe {
        GetTcp6Table(buf as *mut _, size, 0)
    });
    let udp4 = query_iphelper_table_count(|buf, size| unsafe {
        GetUdpTable(buf as *mut _, size, 0)
    });
    let udp6 = query_iphelper_table_count(|buf, size| unsafe {
        GetUdp6Table(buf as *mut _, size, 0)
    });
    (tcp4.saturating_add(tcp6), udp4.saturating_add(udp6))
}

fn query_iphelper_table_count<F>(mut call: F) -> u32
where
    F: FnMut(*mut u8, *mut u32) -> u32,
{
    let mut size: u32 = 0;
    let st = call(null_mut(), &mut size);
    if st != ERROR_INSUFFICIENT_BUFFER || size < 4 {
        return 0;
    }
    let mut buf = vec![0u8; (size as usize) + 64];
    let mut actual_size = buf.len() as u32;
    if call(buf.as_mut_ptr(), &mut actual_size) == NO_ERROR && buf.len() >= 4 {
        u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]])
    } else {
        0
    }
}

// ---------------------------------------------------------------------------
// Native Windows PDH Real-Time Counter Collector (English Counter Paths)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct PdhSample {
    pub scalars: HashMap<&'static str, f64>,
    pub arrays: HashMap<&'static str, Vec<(String, f64)>>,
}

pub struct PdhCollector {
    query: isize,
    scalars: Vec<(&'static str, isize)>,
    arrays: Vec<(&'static str, isize)>,
    ready: bool,
    scratch_buf: Vec<u8>,
}

impl PdhCollector {
    /// Open a PDH query with English counter names (works on any Windows locale).
    pub fn new(p_tid: usize, e_tid: Option<usize>) -> Self {
        let mut query: isize = 0;
        let mut scalars = Vec::new();
        let mut arrays = Vec::new();
        let mut ready = false;

        unsafe {
            if PdhOpenQueryW(null(), 0, &mut query) == ERROR_SUCCESS {
                let p_path = format!(r"\Processor Information(0,{p_tid})\% Processor Performance");
                let mut scalar_specs: Vec<(&'static str, String)> = vec![
                    (
                        "cpu_perf_pct",
                        r"\Processor Information(_Total)\% Processor Performance".to_string(),
                    ),
                    ("p_perf_pct", p_path),
                    ("ctx_switches", r"\System\Context Switches/sec".to_string()),
                    (
                        "interrupts",
                        r"\Processor(_Total)\Interrupts/sec".to_string(),
                    ),
                    (
                        "disk_time_pct",
                        r"\PhysicalDisk(_Total)\% Disk Time".to_string(),
                    ),
                    (
                        "disk_latency_s",
                        r"\PhysicalDisk(_Total)\Avg. Disk sec/Transfer".to_string(),
                    ),
                    (
                        "disk_read_bps",
                        r"\PhysicalDisk(_Total)\Disk Read Bytes/sec".to_string(),
                    ),
                    (
                        "disk_write_bps",
                        r"\PhysicalDisk(_Total)\Disk Write Bytes/sec".to_string(),
                    ),
                    (
                        "disk_read_iops",
                        r"\PhysicalDisk(_Total)\Disk Reads/sec".to_string(),
                    ),
                    (
                        "disk_write_iops",
                        r"\PhysicalDisk(_Total)\Disk Writes/sec".to_string(),
                    ),
                    (
                        "mem_standby_norm",
                        r"\Memory\Standby Cache Normal Priority Bytes".to_string(),
                    ),
                    (
                        "mem_standby_core",
                        r"\Memory\Standby Cache Core Bytes".to_string(),
                    ),
                    (
                        "mem_standby_res",
                        r"\Memory\Standby Cache Reserve Bytes".to_string(),
                    ),
                    (
                        "mem_modified",
                        r"\Memory\Modified Page List Bytes".to_string(),
                    ),
                ];

                if let Some(eid) = e_tid {
                    scalar_specs.push((
                        "e_perf_pct",
                        format!(r"\Processor Information(0,{eid})\% Processor Performance"),
                    ));
                }

                for (key, path) in scalar_specs {
                    let wide = to_wide(&path);
                    let mut counter: isize = 0;
                    if PdhAddEnglishCounterW(query, wide.as_ptr(), 0, &mut counter) == ERROR_SUCCESS
                    {
                        scalars.push((key, counter));
                    }
                }

                let array_specs: [(&'static str, &str); 3] = [
                    (
                        "thermal_hp",
                        r"\Thermal Zone Information(*)\High Precision Temperature",
                    ),
                    ("gpu_engine", r"\GPU Engine(*)\Utilization Percentage"),
                    ("gpu_shared", r"\GPU Adapter Memory(*)\Shared Usage"),
                ];

                for (key, path) in array_specs {
                    let wide = to_wide(path);
                    let mut counter: isize = 0;
                    if PdhAddEnglishCounterW(query, wide.as_ptr(), 0, &mut counter) == ERROR_SUCCESS
                    {
                        arrays.push((key, counter));
                    }
                }

                // Prime first sample (rate counters require two samples)
                let _ = PdhCollectQueryData(query);
                ready = true;
            }
        }

        Self {
            query,
            scalars,
            arrays,
            ready,
            scratch_buf: Vec::new(),
        }
    }

    /// Collect all scalar and wildcard array counters into a fresh `PdhSample`.
    pub fn collect(&mut self) -> PdhSample {
        let mut out = PdhSample::default();
        if !self.ready || self.query == 0 {
            return out;
        }

        unsafe {
            if PdhCollectQueryData(self.query) != ERROR_SUCCESS {
                return out;
            }

            for &(key, counter) in &self.scalars {
                let mut val: PDH_FMT_COUNTERVALUE = zeroed();
                let mut ctype: u32 = 0;
                if PdhGetFormattedCounterValue(counter, PDH_FMT_DOUBLE, &mut ctype, &mut val)
                    == ERROR_SUCCESS
                    && (val.CStatus == 0 || val.CStatus == 1)
                {
                    let v = val.Anonymous.doubleValue;
                    if v.is_finite() {
                        out.scalars.insert(key, v);
                    }
                }
            }

            for &(key, counter) in &self.arrays {
                let mut buf_size: u32 = 0;
                let mut item_count: u32 = 0;
                let st = PdhGetFormattedCounterArrayW(
                    counter,
                    PDH_FMT_DOUBLE,
                    &mut buf_size,
                    &mut item_count,
                    null_mut(),
                );
                if st == PDH_MORE_DATA as u32 && buf_size > 0 {
                    if self.scratch_buf.len() < buf_size as usize {
                        self.scratch_buf.resize(buf_size as usize, 0);
                    }
                    let mut actual_size = self.scratch_buf.len() as u32;
                    let st2 = PdhGetFormattedCounterArrayW(
                        counter,
                        PDH_FMT_DOUBLE,
                        &mut actual_size,
                        &mut item_count,
                        self.scratch_buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W,
                    );
                    if st2 == ERROR_SUCCESS && item_count > 0 {
                        let items = self.scratch_buf.as_ptr() as *const PDH_FMT_COUNTERVALUE_ITEM_W;
                        let mut list = Vec::with_capacity(item_count as usize);
                        for i in 0..(item_count as usize) {
                            let item = &*items.add(i);
                            if (item.FmtValue.CStatus == 0 || item.FmtValue.CStatus == 1)
                                && !item.szName.is_null()
                            {
                                let v = item.FmtValue.Anonymous.doubleValue;
                                if !v.is_finite() {
                                    continue;
                                }
                                if (key == "gpu_engine" && v <= 0.01)
                                    || (key == "gpu_shared" && v <= 0.0)
                                {
                                    continue;
                                }
                                list.push((wide_ptr_to_string(item.szName), v));
                            }
                        }
                        out.arrays.insert(key, list);
                    }
                }
            }
        }

        out
    }
}

impl Drop for PdhCollector {
    fn drop(&mut self) {
        if self.ready && self.query != 0 {
            unsafe {
                let _ = PdhCloseQuery(self.query);
            }
            self.query = 0;
            self.ready = false;
        }
    }
}

// ---------------------------------------------------------------------------
// Dynamic NVIDIA NVML Loader (Zero Link-Time Dependency on nvml.dll)
// ---------------------------------------------------------------------------

const NVML_SUCCESS: u32 = 0;
const NVML_TEMPERATURE_GPU: u32 = 0;
const NVML_CLOCK_GRAPHICS: u32 = 0;
const NVML_CLOCK_MEM: u32 = 2;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct NvmlUtilization {
    gpu: u32,
    memory: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct NvmlMemory {
    total: u64,
    free: u64,
    used: u64,
}

type FnNvmlInit = unsafe extern "C" fn() -> u32;
type FnNvmlShutdown = unsafe extern "C" fn() -> u32;
type FnNvmlDeviceGetCount = unsafe extern "C" fn(*mut u32) -> u32;
type FnNvmlDeviceGetHandleByIndex = unsafe extern "C" fn(u32, *mut *mut c_void) -> u32;
type FnNvmlDeviceGetName = unsafe extern "C" fn(*mut c_void, *mut u8, u32) -> u32;
type FnNvmlDeviceGetUtilizationRates =
    unsafe extern "C" fn(*mut c_void, *mut NvmlUtilization) -> u32;
type FnNvmlDeviceGetMemoryInfo = unsafe extern "C" fn(*mut c_void, *mut NvmlMemory) -> u32;
type FnNvmlDeviceGetTemperature = unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> u32;
type FnNvmlDeviceGetPowerUsage = unsafe extern "C" fn(*mut c_void, *mut u32) -> u32;
type FnNvmlDeviceGetClockInfo = unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> u32;
type FnNvmlDeviceGetCodecUtil = unsafe extern "C" fn(*mut c_void, *mut u32, *mut u32) -> u32;
type FnNvmlDeviceGetPstate = unsafe extern "C" fn(*mut c_void, *mut u32) -> u32;

#[derive(Clone, Debug, Default)]
pub struct NvmlSnapshot {
    pub util_gpu: f32,
    pub util_mem: f32,
    pub vram_used_gb: f32,
    pub vram_total_gb: f32,
    pub temp_c: Option<f32>,
    pub power_w: Option<f32>,
    pub clock_graphics_mhz: u32,
    pub clock_mem_mhz: u32,
    pub enc_pct: u32,
    pub dec_pct: u32,
    pub pstate: String,
}

pub struct NvmlHandle {
    lib: HMODULE,
    device: *mut c_void,
    name: String,
    fn_shutdown: FnNvmlShutdown,
    fn_get_util: Option<FnNvmlDeviceGetUtilizationRates>,
    fn_get_mem: Option<FnNvmlDeviceGetMemoryInfo>,
    fn_get_temp: Option<FnNvmlDeviceGetTemperature>,
    fn_get_power: Option<FnNvmlDeviceGetPowerUsage>,
    fn_get_clock: Option<FnNvmlDeviceGetClockInfo>,
    fn_get_enc: Option<FnNvmlDeviceGetCodecUtil>,
    fn_get_dec: Option<FnNvmlDeviceGetCodecUtil>,
    fn_get_pstate: Option<FnNvmlDeviceGetPstate>,
}

unsafe impl Send for NvmlHandle {}

unsafe fn load_sym<T: Copy>(lib: HMODULE, name: &[u8]) -> Option<T> {
    debug_assert!(name.ends_with(&[0]));
    let ptr = GetProcAddress(lib, name.as_ptr())?;
    Some(std::mem::transmute_copy(&ptr))
}

impl NvmlHandle {
    /// Dynamically load `nvml.dll` at runtime and attach to GPU index 0.
    /// Returns `None` gracefully if no NVIDIA driver or GPU is present.
    pub fn open() -> Option<Self> {
        unsafe {
            let lib = Self::load_nvml_library()?;

            let fn_init: FnNvmlInit =
                load_sym(lib, b"nvmlInit_v2\0").or_else(|| load_sym(lib, b"nvmlInit\0"))?;
            let fn_shutdown: FnNvmlShutdown = load_sym(lib, b"nvmlShutdown\0")?;
            let fn_count: FnNvmlDeviceGetCount = load_sym(lib, b"nvmlDeviceGetCount_v2\0")
                .or_else(|| load_sym(lib, b"nvmlDeviceGetCount\0"))?;
            let fn_handle: FnNvmlDeviceGetHandleByIndex =
                load_sym(lib, b"nvmlDeviceGetHandleByIndex_v2\0")
                    .or_else(|| load_sym(lib, b"nvmlDeviceGetHandleByIndex\0"))?;

            if fn_init() != NVML_SUCCESS {
                let _ = FreeLibrary(lib);
                return None;
            }

            let mut count: u32 = 0;
            if fn_count(&mut count) != NVML_SUCCESS || count == 0 {
                let _ = fn_shutdown();
                let _ = FreeLibrary(lib);
                return None;
            }

            let mut device: *mut c_void = null_mut();
            if fn_handle(0, &mut device) != NVML_SUCCESS || device.is_null() {
                let _ = fn_shutdown();
                let _ = FreeLibrary(lib);
                return None;
            }

            let mut name = String::from("NVIDIA GPU");
            if let Some(fn_name) = load_sym::<FnNvmlDeviceGetName>(lib, b"nvmlDeviceGetName\0") {
                let mut buf = [0u8; 128];
                if fn_name(device, buf.as_mut_ptr(), buf.len() as u32) == NVML_SUCCESS {
                    buf[buf.len() - 1] = 0;
                    if let Ok(cstr) = CStr::from_bytes_until_nul(&buf) {
                        let s = cstr.to_string_lossy().trim().to_string();
                        if !s.is_empty() {
                            name = s;
                        }
                    }
                }
            }

            Some(Self {
                lib,
                device,
                name,
                fn_shutdown,
                fn_get_util: load_sym(lib, b"nvmlDeviceGetUtilizationRates\0"),
                fn_get_mem: load_sym(lib, b"nvmlDeviceGetMemoryInfo\0"),
                fn_get_temp: load_sym(lib, b"nvmlDeviceGetTemperature\0"),
                fn_get_power: load_sym(lib, b"nvmlDeviceGetPowerUsage\0"),
                fn_get_clock: load_sym(lib, b"nvmlDeviceGetClockInfo\0"),
                fn_get_enc: load_sym(lib, b"nvmlDeviceGetEncoderUtilization\0"),
                fn_get_dec: load_sym(lib, b"nvmlDeviceGetDecoderUtilization\0"),
                fn_get_pstate: load_sym(lib, b"nvmlDeviceGetPerformanceState\0"),
            })
        }
    }

    unsafe fn load_nvml_library() -> Option<HMODULE> {
        let primary = to_wide("nvml.dll");
        let h = LoadLibraryW(primary.as_ptr());
        if !h.is_null() {
            return Some(h);
        }
        if let Ok(pf) = std::env::var("ProgramFiles") {
            let fallback = to_wide(&format!(r"{pf}\NVIDIA Corporation\NVSMI\nvml.dll"));
            let h2 = LoadLibraryW(fallback.as_ptr());
            if !h2.is_null() {
                return Some(h2);
            }
        }
        None
    }

    pub fn device_name(&self) -> &str {
        &self.name
    }

    /// Poll live NVIDIA GPU metrics without throwing on unsupported sensors.
    pub fn poll(&self) -> NvmlSnapshot {
        let mut snap = NvmlSnapshot::default();
        let gb = 1024.0_f64 * 1024.0 * 1024.0;

        unsafe {
            if let Some(f) = self.fn_get_util {
                let mut u = NvmlUtilization::default();
                if f(self.device, &mut u) == NVML_SUCCESS {
                    snap.util_gpu = (u.gpu as f32).clamp(0.0, 100.0);
                    snap.util_mem = (u.memory as f32).clamp(0.0, 100.0);
                }
            }

            if let Some(f) = self.fn_get_mem {
                let mut m = NvmlMemory::default();
                if f(self.device, &mut m) == NVML_SUCCESS {
                    snap.vram_used_gb = (m.used as f64 / gb) as f32;
                    snap.vram_total_gb = (m.total as f64 / gb) as f32;
                }
            }

            if let Some(f) = self.fn_get_temp {
                let mut t: u32 = 0;
                if f(self.device, NVML_TEMPERATURE_GPU, &mut t) == NVML_SUCCESS {
                    snap.temp_c = Some(t as f32);
                }
            }

            if let Some(f) = self.fn_get_power {
                let mut mw: u32 = 0;
                if f(self.device, &mut mw) == NVML_SUCCESS {
                    snap.power_w = Some(mw as f32 / 1000.0);
                }
            }

            if let Some(f) = self.fn_get_clock {
                let mut gfx: u32 = 0;
                if f(self.device, NVML_CLOCK_GRAPHICS, &mut gfx) == NVML_SUCCESS {
                    snap.clock_graphics_mhz = gfx;
                }
                let mut mem: u32 = 0;
                if f(self.device, NVML_CLOCK_MEM, &mut mem) == NVML_SUCCESS {
                    snap.clock_mem_mhz = mem;
                }
            }

            if let Some(f) = self.fn_get_enc {
                let mut util: u32 = 0;
                let mut period: u32 = 0;
                if f(self.device, &mut util, &mut period) == NVML_SUCCESS {
                    snap.enc_pct = util.min(100);
                }
            }

            if let Some(f) = self.fn_get_dec {
                let mut util: u32 = 0;
                let mut period: u32 = 0;
                if f(self.device, &mut util, &mut period) == NVML_SUCCESS {
                    snap.dec_pct = util.min(100);
                }
            }

            if let Some(f) = self.fn_get_pstate {
                let mut ps: u32 = 0;
                if f(self.device, &mut ps) == NVML_SUCCESS && ps <= 15 {
                    snap.pstate = format!("P{ps}");
                }
            }
        }

        snap
    }
}

impl Drop for NvmlHandle {
    fn drop(&mut self) {
        unsafe {
            let _ = (self.fn_shutdown)();
            if !self.lib.is_null() {
                let _ = FreeLibrary(self.lib);
                self.lib = null_mut();
            }
        }
    }
}
