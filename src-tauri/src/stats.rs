use nvml_wrapper::Nvml;
use serde::Serialize;
use std::{
    collections::HashMap,
    mem::size_of,
    sync::{
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use sysinfo::{Networks, Pid, ProcessRefreshKind, ProcessesToUpdate, System};
use tauri::{AppHandle, Emitter};
use windows::{
    core::w,
    Win32::System::{
        Performance::*,
        Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
    },
};

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    cpu: f32,
    memory_used: u64,
    memory_total: u64,
    gpu: Option<f32>,
    download: u64,
    upload: u64,
    debug: Option<Debug>,
    battery: Option<Battery>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Battery {
    pub percent: Option<u8>,
    pub charging: bool,
    pub plugged_in: bool,
}

impl Battery {
    pub fn read() -> Option<Self> {
        let mut status = SYSTEM_POWER_STATUS::default();
        unsafe {
            GetSystemPowerStatus(&mut status).ok()?;
        }
        if status.BatteryFlag != u8::MAX && status.BatteryFlag & 128 != 0 {
            return None;
        }
        let percent = (status.BatteryLifePercent <= 100).then_some(status.BatteryLifePercent);
        let charging = status.BatteryFlag != u8::MAX && status.BatteryFlag & 8 != 0;
        let plugged_in = status.ACLineStatus == 1;
        (percent.is_some() || charging).then_some(Self {
            percent,
            charging,
            plugged_in,
        })
    }
}

#[derive(Clone, Serialize)]
struct Debug {
    cpu: f32,
    memory: u64,
}

pub struct Stats {
    queue: Sender<bool>,
    snapshot: Arc<Mutex<Snapshot>>,
}

impl Stats {
    pub fn start(app: AppHandle) -> std::io::Result<Self> {
        let (queue, events) = mpsc::channel();
        let snapshot = Arc::new(Mutex::new(Snapshot::default()));
        let worker_snapshot = snapshot.clone();
        thread::Builder::new()
            .name("felix-stats".into())
            .spawn(move || run(app, events, worker_snapshot))?;
        Ok(Self { queue, snapshot })
    }

    pub fn show(&self, visible: bool) {
        let _ = self.queue.send(visible);
    }

    pub fn get(&self) -> Snapshot {
        let mut snapshot = self.snapshot.lock().unwrap().clone();
        snapshot.battery = Battery::read();
        snapshot
    }
}

fn run(app: AppHandle, events: Receiver<bool>, snapshot: Arc<Mutex<Snapshot>>) {
    while let Ok(visible) = events.recv() {
        if !visible {
            continue;
        }
        let mut system = System::new();
        system.refresh_cpu_usage();
        let mut network = Networks::new_with_refreshed_list();
        let nvml = Nvml::init().ok();
        let mut gpu = if nvml.is_none() {
            GpuCounter::new()
        } else {
            None
        };
        let mut last = Instant::now();
        loop {
            match events.recv_timeout(Duration::from_secs(1)) {
                Ok(false) => break,
                Ok(true) => continue,
                Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => {}
            }
            let now = Instant::now();
            let elapsed = now.duration_since(last).as_secs_f64().max(0.1);
            last = now;
            system.refresh_cpu_usage();
            system.refresh_memory();
            network.refresh(true);
            let mut bytes = (0u64, 0u64);
            for (name, adapter) in &network {
                if !name.to_ascii_lowercase().contains("loopback") {
                    bytes.0 = bytes.0.saturating_add(adapter.received());
                    bytes.1 = bytes.1.saturating_add(adapter.transmitted());
                }
            }
            let gpu = nvml
                .as_ref()
                .and_then(|nvml| {
                    (0..nvml.device_count().unwrap_or(0))
                        .filter_map(|index| {
                            nvml.device_by_index(index)
                                .ok()?
                                .utilization_rates()
                                .ok()
                                .map(|rate| rate.gpu)
                        })
                        .max()
                        .map(|rate| rate as f32)
                })
                .or_else(|| gpu.as_mut().and_then(GpuCounter::usage));
            let debug = if cfg!(debug_assertions) {
                let pid = Pid::from_u32(std::process::id());
                system.refresh_processes_specifics(
                    ProcessesToUpdate::Some(&[pid]),
                    true,
                    ProcessRefreshKind::nothing().with_cpu().with_memory(),
                );
                system.process(pid).map(|process| Debug {
                    cpu: process.cpu_usage() / system.cpus().len().max(1) as f32,
                    memory: process.memory(),
                })
            } else {
                None
            };
            let sample = Snapshot {
                cpu: system.global_cpu_usage(),
                memory_used: system.used_memory(),
                memory_total: system.total_memory(),
                gpu,
                download: (bytes.0 as f64 / elapsed) as u64,
                upload: (bytes.1 as f64 / elapsed) as u64,
                debug,
                battery: Battery::read(),
            };
            *snapshot.lock().unwrap() = sample.clone();
            let _ = app.emit("stats", sample);
        }
    }
}

struct GpuCounter {
    query: isize,
    counter: isize,
}

impl GpuCounter {
    fn new() -> Option<Self> {
        unsafe {
            let mut query = 0;
            if PdhOpenQueryW(None, 0, &mut query) != 0 {
                return None;
            }
            let mut gpu = Self { query, counter: 0 };
            if PdhAddEnglishCounterW(
                query,
                w!(r"\GPU Engine(*)\Utilization Percentage"),
                0,
                &mut gpu.counter,
            ) != 0
            {
                return None;
            }
            PdhCollectQueryData(query);
            Some(gpu)
        }
    }

    fn usage(&mut self) -> Option<f32> {
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return None;
            }
            let (mut length, mut count) = (0, 0);
            if PdhGetFormattedCounterArrayW(
                self.counter,
                PDH_FMT_DOUBLE,
                &mut length,
                &mut count,
                None,
            ) != PDH_MORE_DATA
                || length > 8 * 1024 * 1024
            {
                return None;
            }
            let mut storage = vec![0usize; (length as usize).div_ceil(size_of::<usize>())];
            let rows = storage.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            if PdhGetFormattedCounterArrayW(
                self.counter,
                PDH_FMT_DOUBLE,
                &mut length,
                &mut count,
                Some(rows),
            ) != 0
            {
                return None;
            }
            let mut engines = HashMap::new();
            for item in std::slice::from_raw_parts(rows, count as usize) {
                if item.FmtValue.CStatus > 1 || item.szName.is_null() {
                    continue;
                }
                let name = item.szName.to_string().ok()?;
                if let Some((_, engine)) = name.split_once("_luid_") {
                    *engines.entry(engine.to_owned()).or_insert(0.0) +=
                        item.FmtValue.Anonymous.doubleValue;
                }
            }
            Some(
                engines
                    .into_values()
                    .fold(0.0f64, f64::max)
                    .clamp(0.0, 100.0) as f32,
            )
        }
    }
}

impl Drop for GpuCounter {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.query);
        }
    }
}
