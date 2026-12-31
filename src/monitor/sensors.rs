//! Reads the load of the computer once a second, on its own thread. Only uses what Windows gives
//! to any program, without administrator rights. That leaves out the processor's temperature.

use std::{
    collections::HashMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering::Relaxed},
        mpsc::{RecvTimeoutError, Sender, channel},
    },
    time::Duration,
};

use windows::{
    Wdk::Graphics::Direct3D::*,
    Win32::{
        Foundation::{FILETIME, LUID},
        Graphics::Dxgi::*,
        System::{Performance::*, Registry::*, SystemInformation::*, Threading::GetSystemTimes},
    },
    core::{PCWSTR, w},
};

/// Loads go from 0 to 1. None is what this computer does not tell.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reading {
    pub cpu: Option<f32>,
    pub cpu_ghz: Option<f32>,
    pub gpu: Option<f32>,
    pub gpu_celsius: Option<f32>,
    pub ram: Option<f32>,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
}

#[derive(Default)]
struct Shared {
    reading: Mutex<Reading>,
    /// Someone has looked since the last reading. Nobody does while the wallpaper is paused.
    wanted: AtomicBool,
}

pub struct Sensors {
    shared: Arc<Shared>,
    /// The thread ends when this goes away.
    _alive: Sender<()>,
}

impl Sensors {
    pub fn start() -> Self {
        let shared = Arc::new(Shared::default());
        shared.wanted.store(true, Relaxed);
        let (alive, ended) = channel();
        let theirs = shared.clone();
        // Without the thread the card shows no numbers, and the wallpaper goes on.
        let _ = std::thread::Builder::new().name("sensors".into()).spawn(move || {
            let mut source = Source::new();
            // Loads are the difference between two readings, so the first one comes soon.
            let mut pause = Duration::from_millis(300);
            while let Err(RecvTimeoutError::Timeout) = ended.recv_timeout(pause) {
                if theirs.wanted.swap(false, Relaxed) {
                    let reading = source.read();
                    *theirs.reading.lock().unwrap() = reading;
                    pause = Duration::from_secs(1);
                }
            }
        });
        Self { shared, _alive: alive }
    }

    pub fn latest(&self) -> Reading {
        self.shared.wanted.store(true, Relaxed);
        *self.shared.reading.lock().unwrap()
    }
}

struct Source {
    /// Idle and total time of the processor at the last reading.
    times: Option<(u64, u64)>,
    base_ghz: Option<f32>,
    gpu: Option<Gpu>,
    /// Readings in a row without anything about that graphics card.
    missed: u32,
    counters: Option<Counters>,
}

struct Gpu {
    luid: LUID,
    handle: Option<u32>,
}

struct Counters {
    query: PDH_HQUERY,
    engines: Option<PDH_HCOUNTER>,
    speed: Option<PDH_HCOUNTER>,
}

impl Drop for Counters {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.query) };
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        if let Some(handle) = self.handle {
            let _ = unsafe { D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: handle }) };
        }
    }
}

impl Source {
    fn new() -> Self {
        Self {
            times: times(),
            base_ghz: base_ghz(),
            gpu: Gpu::main(),
            missed: 0,
            counters: Counters::new(),
        }
    }

    fn read(&mut self) -> Reading {
        let now = times();
        let cpu = self.times.zip(now).and_then(|(before, now)| busy(before, now));
        self.times = now;
        if let Some(counters) = &self.counters {
            unsafe { PdhCollectQueryData(counters.query) };
        }
        let counters = self.counters.as_ref();
        let speed = counters.and_then(|c| c.value(c.speed?));
        let engines = counters.and_then(|c| c.values(c.engines?));
        let gpu = self.gpu.as_ref().zip(engines).and_then(|(gpu, engines)| {
            let luid = (gpu.luid.HighPart as u32, gpu.luid.LowPart);
            busiest(&engines, luid)
        });
        self.missed = if gpu.is_some() { 0 } else { self.missed + 1 };
        // Its identifier changes when the driver restarts.
        if self.missed % 15 == 2 {
            self.gpu = Gpu::main();
        }
        let mut memory = MEMORYSTATUSEX {
            dwLength: size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        let known = unsafe { GlobalMemoryStatusEx(&mut memory) }.is_ok() && memory.ullTotalPhys > 0;
        let used = memory.ullTotalPhys.saturating_sub(memory.ullAvailPhys);
        let gb = |bytes: u64| (bytes as f64 / (1u64 << 30) as f64) as f32;
        Reading {
            cpu,
            cpu_ghz: self
                .base_ghz
                .zip(speed)
                .map(|(base, percent)| base * percent as f32 / 100.0),
            gpu,
            gpu_celsius: self.gpu.as_ref().and_then(Gpu::celsius),
            ram: known.then(|| (used as f64 / memory.ullTotalPhys as f64) as f32),
            ram_used_gb: gb(used),
            ram_total_gb: gb(memory.ullTotalPhys),
        }
    }
}

fn times() -> Option<(u64, u64)> {
    let (mut idle, mut kernel, mut user) = Default::default();
    unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.ok()?;
    let ticks = |t: FILETIME| (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64;
    // The time in the kernel includes the idle time.
    Some((ticks(idle), ticks(kernel) + ticks(user)))
}

/// Lets a percentage go over 100. The `windows` crate leaves it out.
const PDH_FMT_NOCAP100: u32 = 0x8000;

fn busy(before: (u64, u64), now: (u64, u64)) -> Option<f32> {
    let (idle, all) = (now.0.checked_sub(before.0)?, now.1.checked_sub(before.1)?);
    (all > 0).then(|| (1.0 - idle as f64 / all as f64).clamp(0.0, 1.0) as f32)
}

/// The speed that Windows counts as 100 %.
fn base_ghz() -> Option<f32> {
    let mut mhz = 0u32;
    let mut size = 4;
    unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0"),
            w!("~MHz"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut mhz).cast()),
            Some(&mut size),
        )
    }
    .ok()
    .ok()?;
    (mhz > 0).then_some(mhz as f32 / 1000.0)
}

impl Gpu {
    /// The one with most memory of its own: in a computer with two, the one for games.
    fn main() -> Option<Self> {
        let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1() }.ok()?;
        let best = (0..)
            .map_while(|i| unsafe { factory.EnumAdapters1(i) }.ok())
            .filter_map(|adapter| unsafe { adapter.GetDesc1() }.ok())
            .filter(|about| about.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0)
            .max_by_key(|about| about.DedicatedVideoMemory)?;
        let mut open = D3DKMT_OPENADAPTERFROMLUID {
            AdapterLuid: best.AdapterLuid,
            ..Default::default()
        };
        let opened = unsafe { D3DKMTOpenAdapterFromLuid(&mut open) }.is_ok();
        Some(Self {
            luid: best.AdapterLuid,
            handle: opened.then_some(open.hAdapter),
        })
    }

    fn celsius(&self) -> Option<f32> {
        let mut data = D3DKMT_ADAPTER_PERFDATA::default();
        let mut query = D3DKMT_QUERYADAPTERINFO {
            hAdapter: self.handle?,
            Type: KMTQAITYPE_ADAPTERPERFDATA,
            pPrivateDriverData: (&raw mut data).cast(),
            PrivateDriverDataSize: size_of_val(&data) as u32,
        };
        unsafe { D3DKMTQueryAdapterInfo(&mut query) }.ok().ok()?;
        // In tenths of a degree. Drivers that do not know it leave a zero.
        (data.Temperature > 0).then_some(data.Temperature as f32 / 10.0)
    }
}

impl Counters {
    fn new() -> Option<Self> {
        let mut query = PDH_HQUERY::default();
        if unsafe { PdhOpenQueryW(None, 0, &mut query) } != 0 {
            return None;
        }
        let add = |path: PCWSTR| {
            let mut counter = PDH_HCOUNTER::default();
            (unsafe { PdhAddEnglishCounterW(query, path, 0, &mut counter) } == 0).then_some(counter)
        };
        let counters = Self {
            query,
            engines: add(w!(r"\GPU Engine(*)\Utilization Percentage")),
            speed: add(w!(r"\Processor Information(_Total)\% Processor Performance")),
        };
        unsafe { PdhCollectQueryData(query) };
        Some(counters)
    }

    fn value(&self, counter: PDH_HCOUNTER) -> Option<f64> {
        let mut value = PDH_FMT_COUNTERVALUE::default();
        let format = PDH_FMT(PDH_FMT_DOUBLE.0 | PDH_FMT_NOCAP100);
        let result = unsafe { PdhGetFormattedCounterValue(counter, format, None, &mut value) };
        (result == 0 && value.CStatus <= 1).then_some(unsafe { value.Anonymous.doubleValue })
    }

    /// The name and value of each instance.
    fn values(&self, counter: PDH_HCOUNTER) -> Option<Vec<(String, f64)>> {
        let (mut size, mut count) = (0, 0);
        unsafe {
            PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, None);
            if size == 0 {
                return None;
            }
            // The names come after the items, in the same memory.
            let item = size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
            let mut items = vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); (size as usize).div_ceil(item)];
            let to = Some(items.as_mut_ptr());
            if PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, to) != 0 {
                return None;
            }
            let good = items[..count as usize].iter().filter(|i| i.FmtValue.CStatus <= 1);
            Some(
                good.map(|i| {
                    (
                        i.szName.to_string().unwrap_or_default(),
                        i.FmtValue.Anonymous.doubleValue,
                    )
                })
                .collect(),
            )
        }
    }
}

/// How busy a graphics card is, from 0 to 1: the load of its busiest engine, as in the Task
/// Manager. Each process has its own entry per engine, with names such as
/// `pid_4_luid_0x00000000_0x00016010_phys_0_eng_0_engtype_3D`. None if there are none.
fn busiest(engines: &[(String, f64)], (high, low): (u32, u32)) -> Option<f32> {
    let ours = format!("luid_0x{high:08x}_0x{low:08x}_").to_lowercase();
    let mut loads: HashMap<String, f64> = HashMap::new();
    for (name, load) in engines {
        let name = name.to_lowercase();
        if let Some((_, engine)) = name.split_once(&ours) {
            *loads.entry(engine.into()).or_default() += load;
        }
    }
    let most = loads.into_values().reduce(f64::max)?;
    Some((most / 100.0).clamp(0.0, 1.0) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_busiest_engine_counts() {
        let engine = |pid, luid, engine, load| {
            let name = format!("pid_{pid}_luid_0x00000000_0x{luid:08X}_phys_0_eng_{engine}");
            (name, load)
        };
        let engines = [
            engine(1, 0x1601A, "0_engtype_3D", 20.0),
            engine(2, 0x1601A, "0_engtype_3D", 15.0),
            engine(1, 0x1601A, "5_engtype_VideoDecode", 30.0),
            engine(1, 0x99, "0_engtype_3D", 90.0),
        ];
        assert_eq!(busiest(&engines, (0, 0x1601A)), Some(0.35));
        assert_eq!(busiest(&engines, (0, 1)), None);
    }

    #[test]
    fn idle_time_is_not_load() {
        assert_eq!(busy((100, 200), (175, 300)), Some(0.25));
        assert_eq!(busy((100, 200), (100, 200)), None);
    }

    #[test]
    fn this_computer_answers() {
        let mut source = Source::new();
        std::thread::sleep(Duration::from_millis(400));
        let reading = source.read();
        println!("{reading:?}");
        assert!((0.0..=1.0).contains(&reading.cpu.unwrap()));
        assert!(reading.ram.unwrap() > 0.0 && reading.ram_used_gb < reading.ram_total_gb);
    }
}
