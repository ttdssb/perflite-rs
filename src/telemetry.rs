//! Real-time hardware telemetry engine running on a lightweight background thread.

use std::collections::{HashMap, VecDeque};
use std::net::{SocketAddr, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use sysinfo::{
    CpuRefreshKind, Disks, MemoryRefreshKind, ProcessRefreshKind, ProcessesToUpdate, RefreshKind,
    System,
};

pub use crate::win_native::BatteryState;

use crate::win_native::{
    detect_hybrid_thread_flags, get_battery_state, get_cpu_registry_info, get_network_adapters,
    get_performance_info, get_tcp_udp_counts, get_uptime_sec, shorten_cpu_name, NetAdapterInfo,
    NvmlHandle, PdhCollector,
};

pub const HISTORY_LEN: usize = 54;

const GB_F64: f64 = 1024.0 * 1024.0 * 1024.0;
const MB_F64: f64 = 1024.0 * 1024.0;

#[derive(Clone, Debug, Default)]
pub struct ProcessMetric {
    pub pid: u32,
    pub name: String,
    pub cpu_pct: f32,
    pub mem_gb: f32,
    pub gpu_pct: f32,
    pub disk_mbps: f32,
}

#[derive(Clone, Debug, Default)]
pub struct PartitionMetric {
    pub mount: String,
    pub used_gb: f32,
    pub total_gb: f32,
    pub percent: f32,
}

#[derive(Clone, Debug, Default)]
pub struct TelemetrySnapshot {
    // Host & static info
    pub username: String,
    pub hostname: String,
    pub cpu_name: String,
    pub cpu_short: String,
    pub physical_cores: usize,
    pub logical_threads: usize,
    pub p_core_threads: usize,
    pub e_core_threads: usize,
    pub p_thread_flags: Vec<bool>,
    pub uptime_sec: u64,

    // CPU real-time
    pub cpu_total: f32,
    pub per_thread: Vec<f32>,
    pub p_avg: f32,
    pub e_avg: f32,
    pub cpu_ghz: f32,
    pub p_ghz: f32,
    pub e_ghz: f32,
    pub cpu_temp_c: Option<f32>,
    pub ctx_switches_k: f32,
    pub interrupts_k: f32,
    pub proc_count: u32,
    pub thread_count: u32,
    pub handle_count_k: f32,

    // dGPU (NVML) + iGPU (PDH)
    pub dgpu_available: bool,
    pub dgpu_name: String,
    pub dgpu_short: String,
    pub dgpu_util: f32,
    pub dgpu_mem_ctrl: f32,
    pub dgpu_vram_used_gb: f32,
    pub dgpu_vram_total_gb: f32,
    pub dgpu_temp_c: Option<f32>,
    pub dgpu_power_w: Option<f32>,
    pub dgpu_clock_mhz: u32,
    pub dgpu_mem_clock_mhz: u32,
    pub dgpu_enc_pct: u32,
    pub dgpu_dec_pct: u32,
    pub dgpu_pstate: String,
    pub igpu_util: f32,
    pub igpu_shared_gb: f32,

    // RAM & Virtual Memory
    pub ram_total_gb: f32,
    pub ram_used_gb: f32,
    pub ram_avail_gb: f32,
    pub ram_pct: f32,
    pub ram_standby_gb: f32,
    pub ram_modified_gb: f32,
    pub ram_commit_gb: f32,
    pub ram_commit_limit_gb: f32,
    pub swap_used_gb: f32,
    pub swap_total_gb: f32,

    // Storage (NVMe / Disk)
    pub disk_active_pct: f32,
    pub disk_read_bps: f64,
    pub disk_write_bps: f64,
    pub disk_read_iops: u32,
    pub disk_write_iops: u32,
    pub disk_latency_ms: f32,
    pub partitions: Vec<PartitionMetric>,

    // Network
    pub net_iface: String,
    pub net_link_mbps: u32,
    pub net_down_bps: f64,
    pub net_up_bps: f64,
    pub net_rx_total_gb: f32,
    pub net_tx_total_gb: f32,
    pub net_ping_ms: Option<f32>,
    pub net_tcp_conns: u32,
    pub net_udp_conns: u32,

    // Battery & Processes
    pub battery: BatteryState,
    pub processes: Vec<ProcessMetric>,

    // Chart ring buffers
    pub hist_cpu: Vec<f32>,
    pub hist_gpu: Vec<f32>,
    pub hist_ram: Vec<f32>,
    pub hist_net_dn: Vec<f32>,
    pub hist_net_up: Vec<f32>,
    pub hist_cpu_temp: Vec<f32>,
    pub hist_gpu_temp: Vec<f32>,
}

impl TelemetrySnapshot {
    fn empty_with_history() -> Self {
        Self {
            dgpu_name: String::from("GPU"),
            dgpu_short: String::from("GPU"),
            net_iface: String::from("Network"),
            battery: BatteryState {
                present: false,
                ac_online: true,
                charging: false,
                discharging: false,
                percent: 100.0,
                rate_w: 0.0,
            },
            hist_cpu: vec![0.0; HISTORY_LEN],
            hist_gpu: vec![0.0; HISTORY_LEN],
            hist_ram: vec![0.0; HISTORY_LEN],
            hist_net_dn: vec![0.0; HISTORY_LEN],
            hist_net_up: vec![0.0; HISTORY_LEN],
            hist_cpu_temp: vec![45.0; HISTORY_LEN],
            hist_gpu_temp: vec![40.0; HISTORY_LEN],
            ..Default::default()
        }
    }
}

pub struct TelemetryEngine {
    latest: Arc<RwLock<TelemetrySnapshot>>,
    running: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    drag_paused: Arc<AtomicBool>,
    interval_ms: Arc<AtomicU64>,
    sampler_handle: Mutex<Option<JoinHandle<()>>>,
    ping_handle: Mutex<Option<JoinHandle<()>>>,
}

impl TelemetryEngine {
    /// Start the background telemetry sampler and async TCP ping thread.
    /// `on_tick` is invoked right after each fresh snapshot is published (e.g., to wake egui repaint).
    pub fn start(interval_ms: u64, on_tick: Option<Box<dyn Fn() + Send + Sync>>) -> Self {
        let latest = Arc::new(RwLock::new(TelemetrySnapshot::empty_with_history()));
        let running = Arc::new(AtomicBool::new(true));
        let paused = Arc::new(AtomicBool::new(false));
        let drag_paused = Arc::new(AtomicBool::new(false));
        let interval = Arc::new(AtomicU64::new(interval_ms.max(400)));
        let ping_ms: Arc<Mutex<Option<f32>>> = Arc::new(Mutex::new(None));

        // Async TCP ping thread (every 4s, zero blocking on main or sampler thread)
        let ping_running = Arc::clone(&running);
        let ping_slot = Arc::clone(&ping_ms);
        let ping_handle = thread::Builder::new()
            .name("perflite-ping".to_string())
            .spawn(move || run_ping_loop(ping_running, ping_slot))
            .ok();

        // Hardware sampler thread
        let samp_latest = Arc::clone(&latest);
        let samp_running = Arc::clone(&running);
        let samp_paused = Arc::clone(&paused);
        let samp_drag_paused = Arc::clone(&drag_paused);
        let samp_interval = Arc::clone(&interval);
        let samp_ping = Arc::clone(&ping_ms);

        let sampler_handle = thread::Builder::new()
            .name("perflite-sampler".to_string())
            .spawn(move || {
                run_sampler_loop(
                    samp_latest,
                    samp_running,
                    samp_paused,
                    samp_drag_paused,
                    samp_interval,
                    samp_ping,
                    on_tick,
                );
            })
            .ok();

        Self {
            latest,
            running,
            paused,
            drag_paused,
            interval_ms: interval,
            sampler_handle: Mutex::new(sampler_handle),
            ping_handle: Mutex::new(ping_handle),
        }
    }

    pub fn latest(&self) -> TelemetrySnapshot {
        self.latest
            .read()
            .map(|guard| guard.clone())
            .unwrap_or_else(|_| TelemetrySnapshot::empty_with_history())
    }

    pub fn set_interval_ms(&self, ms: u64) {
        self.interval_ms.store(ms.max(400), Ordering::Relaxed);
    }

    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::Relaxed);
    }

    pub fn set_drag_paused(&self, paused: bool) {
        self.drag_paused.store(paused, Ordering::Relaxed);
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
        if let Ok(mut guard) = self.sampler_handle.lock() {
            if let Some(h) = guard.take() {
                let _ = h.join();
            }
        }
        if let Ok(mut guard) = self.ping_handle.lock() {
            if let Some(h) = guard.take() {
                let _ = h.join();
            }
        }
    }
}

impl Drop for TelemetryEngine {
    fn drop(&mut self) {
        self.stop();
    }
}

// ---------------------------------------------------------------------------
// Background Workers
// ---------------------------------------------------------------------------

fn run_ping_loop(running: Arc<AtomicBool>, ping_slot: Arc<Mutex<Option<f32>>>) {
    let targets: [SocketAddr; 3] = [
        SocketAddr::from(([223, 5, 5, 5], 53)),
        SocketAddr::from(([1, 1, 1, 1], 53)),
        SocketAddr::from(([8, 8, 8, 8], 53)),
    ];
    let timeout = Duration::from_millis(1500);

    while running.load(Ordering::Relaxed) {
        let mut measured = None;
        for addr in &targets {
            if !running.load(Ordering::Relaxed) {
                return;
            }
            let t0 = Instant::now();
            if let Ok(stream) = TcpStream::connect_timeout(addr, timeout) {
                let rtt = t0.elapsed().as_secs_f32() * 1000.0;
                drop(stream);
                measured = Some(rtt);
                break;
            }
        }
        if let Ok(mut guard) = ping_slot.lock() {
            *guard = measured;
        }
        // Sleep 4 seconds in 100ms increments for fast shutdown
        for _ in 0..40 {
            if !running.load(Ordering::Relaxed) {
                return;
            }
            thread::sleep(Duration::from_millis(100));
        }
    }
}

fn run_sampler_loop(
    latest: Arc<RwLock<TelemetrySnapshot>>,
    running: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    drag_paused: Arc<AtomicBool>,
    interval_ms: Arc<AtomicU64>,
    ping_slot: Arc<Mutex<Option<f32>>>,
    on_tick: Option<Box<dyn Fn() + Send + Sync>>,
) {
    // 1. Static hardware discovery
    let username = std::env::var("USERNAME").unwrap_or_else(|_| String::from("User"));
    let hostname = System::host_name().unwrap_or_else(|| String::from("Host"));
    let (cpu_name, base_ghz) = get_cpu_registry_info();
    let cpu_short = shorten_cpu_name(&cpu_name);

    let mut sys = System::new_with_specifics(
        RefreshKind::nothing()
            .with_cpu(CpuRefreshKind::nothing().with_cpu_usage().with_frequency())
            .with_memory(MemoryRefreshKind::everything()),
    );
    let mut disks = Disks::new_with_refreshed_list();

    let physical_cores = sys.physical_core_count().unwrap_or(1).max(1);
    let logical_threads = sys.cpus().len().max(1);
    let p_flags = detect_hybrid_thread_flags(logical_threads);
    let p_tids: Vec<usize> = p_flags
        .iter()
        .enumerate()
        .filter_map(|(i, &is_p)| is_p.then_some(i))
        .collect();
    let e_tids: Vec<usize> = p_flags
        .iter()
        .enumerate()
        .filter_map(|(i, &is_p)| (!is_p).then_some(i))
        .collect();

    // 2. Dynamic NVML & Native PDH initialization
    let nvml = NvmlHandle::open();
    let (dgpu_available, dgpu_name, dgpu_short) = if let Some(ref handle) = nvml {
        let name = handle.device_name().to_string();
        let short = shorten_gpu_name(&name);
        (true, name, short)
    } else {
        (false, String::from("GPU"), String::from("GPU"))
    };

    let mut pdh = PdhCollector::new(p_tids.first().copied().unwrap_or(0), e_tids.first().copied());

    // 3. Prime CPU, process, and network counters so tick 0 has real deltas
    let proc_refresh = ProcessRefreshKind::nothing()
        .with_cpu()
        .with_memory()
        .with_disk_usage();
    sys.refresh_cpu_usage();
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, proc_refresh);

    let init_adapters = get_network_adapters();
    let mut prev_net_bytes: HashMap<String, (u64, u64)> = init_adapters
        .iter()
        .map(|a| (a.alias.clone(), (a.in_octets, a.out_octets)))
        .collect();
    let mut prev_ts = Instant::now();

    // Ring buffers
    let mut hist_cpu: VecDeque<f32> = VecDeque::from(vec![0.0; HISTORY_LEN]);
    let mut hist_gpu: VecDeque<f32> = VecDeque::from(vec![0.0; HISTORY_LEN]);
    let mut hist_ram: VecDeque<f32> = VecDeque::from(vec![0.0; HISTORY_LEN]);
    let mut hist_net_dn: VecDeque<f32> = VecDeque::from(vec![0.0; HISTORY_LEN]);
    let mut hist_net_up: VecDeque<f32> = VecDeque::from(vec![0.0; HISTORY_LEN]);
    let mut hist_cpu_temp: VecDeque<f32> = VecDeque::from(vec![45.0; HISTORY_LEN]);
    let mut hist_gpu_temp: VecDeque<f32> = VecDeque::from(vec![40.0; HISTORY_LEN]);

    // Slow-refresh caches
    let mut partitions = collect_partitions(&disks);
    let (mut tcp_conns, mut udp_conns) = (0u32, 0u32);
    let mut cached_procs: Vec<ProcessMetric> = Vec::new();
    let mut last_proc_scan = Instant::now();
    let mut tick_idx: u64 = 0;

    // Brief prime delta so tick 0 shows live rates immediately
    thread::sleep(Duration::from_millis(180));

    while running.load(Ordering::Relaxed) {
        if paused.load(Ordering::Relaxed) || drag_paused.load(Ordering::Relaxed) {
            thread::sleep(Duration::from_millis(50));
            continue;
        }

        let t_start = Instant::now();
        let dt = t_start.duration_since(prev_ts).as_secs_f64().max(0.15);
        prev_ts = t_start;

        let mut snap = TelemetrySnapshot {
            username: username.clone(),
            hostname: hostname.clone(),
            cpu_name: cpu_name.clone(),
            cpu_short: cpu_short.clone(),
            physical_cores,
            logical_threads,
            p_core_threads: p_tids.len(),
            e_core_threads: e_tids.len(),
            p_thread_flags: p_flags.clone(),
            uptime_sec: get_uptime_sec(),
            dgpu_available,
            dgpu_name: dgpu_name.clone(),
            dgpu_short: dgpu_short.clone(),
            net_iface: String::from("Network"),
            ..Default::default()
        };

        // --- 1. Native PDH collection ---
        let pdh_sample = pdh.collect();

        // --- 2. CPU per-thread & clocks ---
        sys.refresh_cpu_usage();
        let mut per_thread: Vec<f32> = sys
            .cpus()
            .iter()
            .map(|c| c.cpu_usage().clamp(0.0, 100.0))
            .collect();
        per_thread.resize(logical_threads, 0.0);

        snap.cpu_total =
            per_thread.iter().copied().sum::<f32>() / (per_thread.len().max(1) as f32);
        snap.p_avg = if !p_tids.is_empty() {
            p_tids.iter().map(|&i| per_thread[i]).sum::<f32>() / (p_tids.len() as f32)
        } else {
            snap.cpu_total
        };
        snap.e_avg = if !e_tids.is_empty() {
            e_tids.iter().map(|&i| per_thread[i]).sum::<f32>() / (e_tids.len() as f32)
        } else {
            snap.cpu_total
        };
        snap.per_thread = per_thread;

        let cpu_perf = pdh_sample.scalars.get("cpu_perf_pct").copied().unwrap_or(0.0);
        if cpu_perf > 5.0 {
            snap.cpu_ghz = base_ghz * (cpu_perf as f32 / 100.0);
        } else {
            let mhz = sys.cpus().first().map(|c| c.frequency()).unwrap_or(0);
            snap.cpu_ghz = if mhz > 0 { mhz as f32 / 1000.0 } else { base_ghz };
        }

        let p_perf = pdh_sample.scalars.get("p_perf_pct").copied().unwrap_or(0.0);
        snap.p_ghz = if p_perf > 5.0 {
            base_ghz * (p_perf as f32 / 100.0)
        } else {
            snap.cpu_ghz
        };

        let e_perf = pdh_sample.scalars.get("e_perf_pct").copied().unwrap_or(0.0);
        snap.e_ghz = if e_perf > 5.0 {
            base_ghz * (e_perf as f32 / 100.0)
        } else {
            snap.cpu_ghz
        };

        snap.ctx_switches_k =
            (pdh_sample.scalars.get("ctx_switches").copied().unwrap_or(0.0) / 1000.0) as f32;
        snap.interrupts_k =
            (pdh_sample.scalars.get("interrupts").copied().unwrap_or(0.0) / 1000.0) as f32;

        // Thermal zones (High Precision Temperature is in tenths of Kelvin)
        if let Some(zones) = pdh_sample.arrays.get("thermal_hp") {
            let max_temp = zones
                .iter()
                .map(|(_, raw_k)| ((*raw_k / 10.0) - 273.15) as f32)
                .filter(|&c| (15.0..=115.0).contains(&c))
                .fold(None::<f32>, |acc, c| Some(acc.map_or(c, |m| m.max(c))));
            snap.cpu_temp_c = max_temp;
        }

        // --- 3. Win32 PerformanceInfo & RAM ---
        let pinfo = get_performance_info();
        sys.refresh_memory();
        let ram_total_bytes = sys.total_memory();
        let ram_avail_bytes = sys.available_memory();
        let ram_used_bytes = ram_total_bytes.saturating_sub(ram_avail_bytes);

        snap.proc_count = pinfo.process_count;
        snap.thread_count = pinfo.thread_count;
        snap.handle_count_k = pinfo.handle_count as f32 / 1000.0;
        snap.ram_total_gb = (ram_total_bytes as f64 / GB_F64) as f32;
        snap.ram_used_gb = (ram_used_bytes as f64 / GB_F64) as f32;
        snap.ram_avail_gb = (ram_avail_bytes as f64 / GB_F64) as f32;
        snap.ram_pct = if ram_total_bytes > 0 {
            ((ram_used_bytes as f64 / ram_total_bytes as f64) * 100.0).clamp(0.0, 100.0) as f32
        } else {
            0.0
        };

        let standby_bytes = pdh_sample.scalars.get("mem_standby_norm").copied().unwrap_or(0.0)
            + pdh_sample.scalars.get("mem_standby_core").copied().unwrap_or(0.0)
            + pdh_sample.scalars.get("mem_standby_res").copied().unwrap_or(0.0);
        snap.ram_standby_gb = if standby_bytes > 0.0 {
            (standby_bytes / GB_F64) as f32
        } else {
            pinfo.system_cache_gb
        };
        snap.ram_modified_gb =
            (pdh_sample.scalars.get("mem_modified").copied().unwrap_or(0.0) / GB_F64) as f32;
        snap.ram_commit_gb = pinfo.commit_total_gb;
        snap.ram_commit_limit_gb = pinfo.commit_limit_gb;
        snap.swap_used_gb = (sys.used_swap() as f64 / GB_F64) as f32;
        snap.swap_total_gb = (sys.total_swap() as f64 / GB_F64) as f32;

        // --- 4. NVIDIA dGPU (NVML) ---
        if let Some(ref handle) = nvml {
            let gpu = handle.poll();
            snap.dgpu_util = gpu.util_gpu;
            snap.dgpu_mem_ctrl = gpu.util_mem;
            snap.dgpu_vram_used_gb = gpu.vram_used_gb;
            snap.dgpu_vram_total_gb = gpu.vram_total_gb;
            snap.dgpu_temp_c = gpu.temp_c;
            snap.dgpu_power_w = gpu.power_w;
            snap.dgpu_clock_mhz = gpu.clock_graphics_mhz;
            snap.dgpu_mem_clock_mhz = gpu.clock_mem_mhz;
            snap.dgpu_enc_pct = gpu.enc_pct;
            snap.dgpu_dec_pct = gpu.dec_pct;
            snap.dgpu_pstate = gpu.pstate;
        }

        // --- 5. Per-PID GPU & iGPU via PDH GPU Engine ---
        let mut pid_gpu: HashMap<u32, f32> = HashMap::new();
        let mut luid_engine_totals: HashMap<String, HashMap<String, f32>> = HashMap::new();

        if let Some(entries) = pdh_sample.arrays.get("gpu_engine") {
            for (inst, val) in entries {
                let v = *val as f32;
                if v <= 0.01 {
                    continue;
                }
                if let Some(pid_num) = extract_pid(inst) {
                    let entry = pid_gpu.entry(pid_num).or_insert(0.0);
                    *entry = (*entry + v).min(100.0);
                }
                if let Some(luid) = extract_luid(inst) {
                    let eng = extract_engtype(inst);
                    let eng_map = luid_engine_totals.entry(luid).or_default();
                    let cur = eng_map.entry(eng.to_string()).or_insert(0.0);
                    *cur += v;
                }
            }
        }

        if !luid_engine_totals.is_empty() {
            let mut adapter_utils: Vec<f32> = luid_engine_totals
                .values()
                .map(|ed| ed.values().copied().fold(0.0_f32, f32::max).min(100.0))
                .collect();
            adapter_utils.sort_by(|a, b| b.total_cmp(a));

            if snap.dgpu_available {
                if adapter_utils.len() >= 2 {
                    let d0 = (adapter_utils[0] - snap.dgpu_util).abs();
                    let d1 = (adapter_utils[1] - snap.dgpu_util).abs();
                    snap.igpu_util = if d0 <= d1 {
                        adapter_utils[1]
                    } else {
                        adapter_utils[0]
                    };
                } else {
                    snap.igpu_util = 0.0;
                }
            } else {
                snap.igpu_util = adapter_utils[0];
            }
        }

        if let Some(shared_entries) = pdh_sample.arrays.get("gpu_shared") {
            let shared_vals: Vec<f64> = shared_entries
                .iter()
                .map(|(_, v)| *v)
                .filter(|&v| v > 0.0)
                .collect();
            if !shared_vals.is_empty() {
                let chosen = if shared_vals.len() > 1 {
                    shared_vals.into_iter().fold(f64::INFINITY, f64::min)
                } else {
                    shared_vals[0]
                };
                if chosen.is_finite() {
                    snap.igpu_shared_gb = (chosen / GB_F64) as f32;
                }
            }
        }

        // --- 6. Disk / NVMe (PDH PhysicalDisk) ---
        snap.disk_read_bps = pdh_sample
            .scalars
            .get("disk_read_bps")
            .copied()
            .unwrap_or(0.0)
            .max(0.0);
        snap.disk_write_bps = pdh_sample
            .scalars
            .get("disk_write_bps")
            .copied()
            .unwrap_or(0.0)
            .max(0.0);
        snap.disk_active_pct = (pdh_sample
            .scalars
            .get("disk_time_pct")
            .copied()
            .unwrap_or(0.0) as f32)
            .clamp(0.0, 100.0);
        snap.disk_latency_ms = (pdh_sample
            .scalars
            .get("disk_latency_s")
            .copied()
            .unwrap_or(0.0)
            * 1000.0)
            .max(0.0) as f32;
        snap.disk_read_iops = pdh_sample
            .scalars
            .get("disk_read_iops")
            .copied()
            .unwrap_or(0.0)
            .max(0.0) as u32;
        snap.disk_write_iops = pdh_sample
            .scalars
            .get("disk_write_iops")
            .copied()
            .unwrap_or(0.0)
            .max(0.0) as u32;

        // --- 7. Network (Physical NICs only to avoid WinTUN/virtual double counting) ---
        let adapters = get_network_adapters();
        let (iface_name, link_mbps, selected_aliases) = select_active_net_adapters(&adapters);
        snap.net_iface = iface_name;
        snap.net_link_mbps = link_mbps;

        let mut dn_delta_bytes = 0.0_f64;
        let mut up_delta_bytes = 0.0_f64;
        let mut rx_total_bytes = 0.0_f64;
        let mut tx_total_bytes = 0.0_f64;

        for a in &adapters {
            if selected_aliases.iter().any(|s| s == &a.alias) {
                rx_total_bytes += a.in_octets as f64;
                tx_total_bytes += a.out_octets as f64;
                if let Some(&(prev_in, prev_out)) = prev_net_bytes.get(&a.alias) {
                    dn_delta_bytes += a.in_octets.saturating_sub(prev_in) as f64;
                    up_delta_bytes += a.out_octets.saturating_sub(prev_out) as f64;
                }
            }
        }
        prev_net_bytes.clear();
        for a in &adapters {
            prev_net_bytes.insert(a.alias.clone(), (a.in_octets, a.out_octets));
        }

        snap.net_down_bps = dn_delta_bytes / dt;
        snap.net_up_bps = up_delta_bytes / dt;
        snap.net_rx_total_gb = (rx_total_bytes / GB_F64) as f32;
        snap.net_tx_total_gb = (tx_total_bytes / GB_F64) as f32;

        // Refresh slow-changing partitions & socket counts every ~5 ticks
        if tick_idx % 5 == 0 {
            disks.refresh(true);
            partitions = collect_partitions(&disks);
            let (tcp, udp) = get_tcp_udp_counts();
            tcp_conns = tcp;
            udp_conns = udp;
        }
        snap.partitions = partitions.clone();
        snap.net_tcp_conns = tcp_conns;
        snap.net_udp_conns = udp_conns;
        snap.net_ping_ms = ping_slot.lock().ok().and_then(|g| *g);

        // --- 8. Battery ---
        snap.battery = get_battery_state();

        // --- 9. Top Processes (cached cadence >= 0.9s) ---
        let now_proc = Instant::now();
        if tick_idx == 0 || now_proc.duration_since(last_proc_scan) >= Duration::from_millis(900) {
            let proc_dt = if tick_idx == 0 {
                dt
            } else {
                now_proc.duration_since(last_proc_scan).as_secs_f64().max(0.2)
            };
            last_proc_scan = now_proc;

            sys.refresh_processes_specifics(ProcessesToUpdate::All, true, proc_refresh);
            let mut procs_out = Vec::with_capacity(64);
            let denom = logical_threads.max(1) as f32;

            for (pid_obj, proc_) in sys.processes() {
                let pid = pid_obj.as_u32();
                if pid == 0 {
                    continue;
                }
                let cpu_norm = (proc_.cpu_usage() / denom).clamp(0.0, 100.0);
                let mem_gb = (proc_.memory() as f64 / GB_F64) as f32;
                let du = proc_.disk_usage();
                let disk_mbps =
                    ((du.read_bytes.saturating_add(du.written_bytes)) as f64 / proc_dt / MB_F64)
                        as f32;
                let gpu_pct = pid_gpu.get(&pid).copied().unwrap_or(0.0);

                if cpu_norm >= 0.05 || mem_gb >= 0.04 || gpu_pct >= 0.5 || disk_mbps >= 0.1 {
                    let name = proc_.name().to_string_lossy().into_owned();
                    let name = if name.is_empty() {
                        format!("pid:{pid}")
                    } else {
                        name
                    };
                    procs_out.push(ProcessMetric {
                        pid,
                        name,
                        cpu_pct: cpu_norm,
                        mem_gb,
                        gpu_pct,
                        disk_mbps,
                    });
                }
            }
            cached_procs = procs_out;
        }
        snap.processes = cached_procs.clone();

        // --- 10. Push history buffers (pre-fill baseline on tick 0 so charts start smooth) ---
        let gpu_val = if snap.dgpu_available {
            snap.dgpu_util
        } else {
            snap.igpu_util
        };
        let dn_kbs = (snap.net_down_bps / 1024.0) as f32;
        let up_kbs = (snap.net_up_bps / 1024.0) as f32;

        if tick_idx == 0 {
            fill_ring(&mut hist_cpu, snap.cpu_total);
            fill_ring(&mut hist_gpu, gpu_val);
            fill_ring(&mut hist_ram, snap.ram_pct);
            fill_ring(&mut hist_net_dn, dn_kbs);
            fill_ring(&mut hist_net_up, up_kbs);
            if let Some(t) = snap.cpu_temp_c {
                fill_ring(&mut hist_cpu_temp, t);
            }
            if let Some(t) = snap.dgpu_temp_c {
                fill_ring(&mut hist_gpu_temp, t);
            }
        } else {
            push_ring(&mut hist_cpu, snap.cpu_total);
            push_ring(&mut hist_gpu, gpu_val);
            push_ring(&mut hist_ram, snap.ram_pct);
            push_ring(&mut hist_net_dn, dn_kbs);
            push_ring(&mut hist_net_up, up_kbs);
            if let Some(t) = snap.cpu_temp_c {
                push_ring(&mut hist_cpu_temp, t);
            }
            if let Some(t) = snap.dgpu_temp_c {
                push_ring(&mut hist_gpu_temp, t);
            }
        }

        snap.hist_cpu = hist_cpu.iter().copied().collect();
        snap.hist_gpu = hist_gpu.iter().copied().collect();
        snap.hist_ram = hist_ram.iter().copied().collect();
        snap.hist_net_dn = hist_net_dn.iter().copied().collect();
        snap.hist_net_up = hist_net_up.iter().copied().collect();
        snap.hist_cpu_temp = hist_cpu_temp.iter().copied().collect();
        snap.hist_gpu_temp = hist_gpu_temp.iter().copied().collect();

        // Publish snapshot & wake UI repaint
        if let Ok(mut guard) = latest.write() {
            *guard = snap;
        }
        if let Some(ref cb) = on_tick {
            cb();
        }
        tick_idx = tick_idx.wrapping_add(1);

        // Responsive sliced sleep
        let target_ms = interval_ms.load(Ordering::Relaxed).max(400);
        let elapsed = t_start.elapsed();
        let target = Duration::from_millis(target_ms);
        let sleep_left = target.saturating_sub(elapsed).max(Duration::from_millis(50));

        let mut slept = Duration::ZERO;
        while slept < sleep_left && running.load(Ordering::Relaxed) {
            let chunk = (sleep_left - slept).min(Duration::from_millis(80));
            thread::sleep(chunk);
            slept += chunk;
        }
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn fill_ring(ring: &mut VecDeque<f32>, val: f32) {
    ring.clear();
    for _ in 0..HISTORY_LEN {
        ring.push_back(val);
    }
}

fn push_ring(ring: &mut VecDeque<f32>, val: f32) {
    if ring.len() >= HISTORY_LEN {
        ring.pop_front();
    }
    ring.push_back(val);
}

fn shorten_gpu_name(name: &str) -> String {
    name.replace("NVIDIA GeForce ", "")
        .replace("NVIDIA ", "")
        .replace(" Laptop GPU", " Laptop")
        .trim()
        .to_string()
}

fn is_virtual_nic(a: &NetAdapterInfo) -> bool {
    // WinTUN / virtual tunnel adapters often report 4294 Mbps (0xFFFFFFFF bps sentinel)
    if a.link_mbps == 4294 || a.link_mbps >= 40_000 {
        return true;
    }
    // IF_TYPE_SOFTWARE_LOOPBACK (24) or IF_TYPE_TUNNEL (131)
    if a.if_type == 24 || a.if_type == 131 || !a.is_hardware {
        return true;
    }
    let alias_low = a.alias.to_ascii_lowercase();
    let desc_low = a.description.to_ascii_lowercase();
    const VIRTUAL_KEYWORDS: [&str; 20] = [
        "loopback",
        "vethernet",
        "virtual",
        "wsl",
        "wintun",
        "tailscale",
        "wireguard",
        "zerotier",
        "vmware",
        "vbox",
        "hyper-v",
        "bluetooth",
        "npcap",
        "teredo",
        "isatap",
        "tun",
        "tap",
        "miniport",
        "kernel debug",
        "qos packet",
    ];
    VIRTUAL_KEYWORDS
        .iter()
        .any(|k| alias_low.contains(k) || desc_low.contains(k))
}

fn select_active_net_adapters(adapters: &[NetAdapterInfo]) -> (String, u32, Vec<String>) {
    let mut phys_up: Vec<&NetAdapterInfo> = Vec::new();
    let mut fallback_up: Vec<&NetAdapterInfo> = Vec::new();

    for a in adapters {
        if !a.is_up {
            continue;
        }
        if a.if_type == 24 || a.alias.to_ascii_lowercase().contains("loopback") {
            continue;
        }
        if is_virtual_nic(a) {
            fallback_up.push(a);
        } else {
            phys_up.push(a);
        }
    }

    let mut candidates = if !phys_up.is_empty() {
        phys_up.clone()
    } else {
        fallback_up
    };
    if candidates.is_empty() {
        return (String::from("Network"), 0, Vec::new());
    }

    candidates.sort_by(|a, b| {
        let sa = if a.link_mbps < 40_000 { a.link_mbps } else { 0 };
        let sb = if b.link_mbps < 40_000 { b.link_mbps } else { 0 };
        sb.cmp(&sa)
    });

    let best = candidates[0];
    let selected = if !phys_up.is_empty() {
        phys_up.iter().map(|a| a.alias.clone()).collect()
    } else {
        vec![best.alias.clone()]
    };
    (best.alias.clone(), best.link_mbps, selected)
}

fn collect_partitions(disks: &Disks) -> Vec<PartitionMetric> {
    let mut out = Vec::new();
    for disk in disks.list() {
        let total = disk.total_space();
        if total == 0 {
            continue;
        }
        let fs = disk.file_system().to_string_lossy();
        if fs.is_empty() {
            continue;
        }
        let avail = disk.available_space();
        let used = total.saturating_sub(avail);
        let mount = disk
            .mount_point()
            .to_string_lossy()
            .trim_end_matches('\\')
            .to_string();
        if mount.is_empty() {
            continue;
        }
        let pct = ((used as f64 / total as f64) * 100.0).clamp(0.0, 100.0) as f32;
        out.push(PartitionMetric {
            mount,
            used_gb: (used as f64 / GB_F64) as f32,
            total_gb: (total as f64 / GB_F64) as f32,
            percent: pct,
        });
    }
    out.sort_by(|a, b| a.mount.cmp(&b.mount));
    out.truncate(4);
    out
}

fn extract_pid(inst: &str) -> Option<u32> {
    let low = inst.to_ascii_lowercase();
    let idx = low.find("pid_")?;
    let rest = &inst[idx + 4..];
    let end = rest.find('_').unwrap_or(rest.len());
    rest[..end].parse::<u32>().ok()
}

fn extract_luid(inst: &str) -> Option<String> {
    let low = inst.to_ascii_lowercase();
    let idx = low.find("luid_")?;
    let rest = &low[idx + 5..];
    // Expect "0x<hex>_0x<hex>_"
    let first_sep = rest.find('_')?;
    let after_first = &rest[first_sep + 1..];
    let second_sep = after_first.find('_').unwrap_or(after_first.len());
    let luid = &rest[..first_sep + 1 + second_sep];
    if luid.starts_with("0x") {
        Some(luid.to_string())
    } else {
        None
    }
}

fn extract_engtype(inst: &str) -> &str {
    if let Some(pos) = inst.rfind("engtype_") {
        &inst[pos + 8..]
    } else {
        "3D"
    }
}
