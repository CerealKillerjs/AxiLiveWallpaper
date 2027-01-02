//! Plays the background in a window, on its own thread, so menus and the panel never stop it.

use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed},
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};

use windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE, HWND, LPARAM, WAIT_OBJECT_0, WPARAM},
        Graphics::{
            Direct3D11::{ID3D11Device, ID3D11Texture2D},
            Dxgi::{Common::*, *},
            Gdi::*,
        },
        System::{SystemInformation::GetLocalTime, Threading::*},
        UI::WindowsAndMessaging::*,
    },
    core::{HRESULT, Interface, Result},
};

use crate::{
    city::{self, City},
    cycle::{self, Cycle, Stage, renderer::View},
    drift::world::{self, World, ease},
    film,
    gpu::FORMAT,
    lights::{Lights, eye::Eye},
    monitor::{
        sensors::Sensors,
        widget::{self, Widget},
    },
    settings::{Background, Settings},
    tunnel::{self, Tunnel},
    wave::{
        self,
        look::{DRIFT, ENTRANCE_MS, entrance, night, shade},
        renderer::Scene,
        spline::Spline,
    },
};

/// Posted to the owner. `wparam` is the id of the player and `lparam` 1 when the first frame
/// is on screen or 0 when it failed; see `Player::error`.
pub const WM_PLAYER: u32 = WM_APP + 1;

/// Seconds that each background stays in the preview.
const HURRY: f64 = 10.0;

/// A success code of Present that the `windows` crate leaves out.
const DXGI_STATUS_OCCLUDED: HRESULT = HRESULT(0x087A0001);

struct Shared {
    window: isize,
    owner: isize,
    id: usize,
    settings: Settings,
    /// Seconds until the background turns into the next one, or 0 to keep it.
    turn: f64,
    wake: HANDLE,
    stop: AtomicBool,
    paused: AtomicBool,
    size: AtomicU64,
    dpi: AtomicU32,
    /// The top right corner for the monitor, in pixels.
    corner: AtomicU64,
    /// The refresh rate of the screen may have changed.
    display: AtomicBool,
    frames: AtomicU32,
    error: Mutex<String>,
}

// The event handle may be used from any thread.
unsafe impl Send for Shared {}
unsafe impl Sync for Shared {}

impl Drop for Shared {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.wake) };
    }
}

/// Where the background goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub size: (u32, u32),
    /// The top right corner that the user sees free, in pixels of the window.
    pub corner: (u32, u32),
    pub dpi: u32,
}

pub struct Player {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Player {
    /// `hurry` shortens the wait between changes, to see them.
    pub fn new(window: HWND, owner: HWND, id: usize, settings: Settings, place: Place, hurry: bool) -> Result<Self> {
        let shared = Arc::new(Shared {
            window: window.0 as isize,
            owner: owner.0 as isize,
            id,
            settings,
            turn: match settings.turn {
                0 => 0.0,
                _ if hurry => HURRY,
                minutes => minutes as f64 * 60.0,
            },
            wake: unsafe { CreateEventW(None, false, false, None)? },
            stop: AtomicBool::new(false),
            paused: AtomicBool::new(false),
            size: AtomicU64::new(pack(place.size)),
            dpi: AtomicU32::new(place.dpi),
            corner: AtomicU64::new(pack(place.corner)),
            display: AtomicBool::new(false),
            frames: AtomicU32::new(0),
            error: Mutex::default(),
        });
        let theirs = shared.clone();
        let thread = std::thread::Builder::new()
            .name("player".into())
            .spawn(move || run(&theirs))
            .map_err(|_| windows::core::Error::from_thread())?;
        Ok(Self {
            shared,
            thread: Some(thread),
        })
    }

    pub fn set_paused(&self, paused: bool) {
        if self.shared.paused.swap(paused, Relaxed) != paused {
            self.wake();
        }
    }

    pub fn move_to(&self, place: Place) {
        self.shared.size.store(pack(place.size), Relaxed);
        self.shared.dpi.store(place.dpi, Relaxed);
        self.shared.corner.store(pack(place.corner), Relaxed);
        self.wake();
    }

    pub fn display_changed(&self) {
        self.shared.display.store(true, Relaxed);
    }

    pub fn error(&self) -> String {
        self.shared.error.lock().unwrap().clone()
    }

    /// Frames drawn so far.
    pub fn frames(&self) -> u32 {
        self.shared.frames.load(Relaxed)
    }

    fn wake(&self) {
        let _ = unsafe { SetEvent(self.shared.wake) };
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        use std::os::windows::io::AsRawHandle;
        self.shared.stop.store(true, Relaxed);
        self.wake();
        let Some(thread) = self.thread.take() else {
            return;
        };
        // Direct3D may be waiting for this thread to answer a window message.
        let handle = HANDLE(thread.as_raw_handle());
        unsafe {
            while MsgWaitForMultipleObjects(Some(&[handle]), false, INFINITE, QS_SENDMESSAGE) != WAIT_OBJECT_0 {
                let _ = PeekMessageW(&mut MSG::default(), None, 0, 0, PM_NOREMOVE | PM_QS_SENDMESSAGE);
            }
        }
        let _ = thread.join();
    }
}

fn pack(size: (u32, u32)) -> u64 {
    (size.0 as u64) << 32 | size.1 as u64
}

/// The animation, which survives when the graphics driver restarts.
enum Motion {
    Wave(Box<Spline>),
    Tunnel(Tunnel),
    Drift(Box<World>),
    City(City),
    /// All of them, one after another.
    Cycle(Box<Cycle>),
}

enum Renderer {
    Wave(wave::renderer::Renderer),
    Tunnel(film::Renderer<tunnel::Moment>),
    Drift(film::Renderer<world::Moment>),
    City(film::Renderer<city::Moment>),
    Cycle(Box<cycle::renderer::Renderer>),
}

struct Clock {
    motion: Motion,
    /// Seconds of animation.
    time: f64,
    /// Milliseconds since the entrance began.
    entrance: f64,
    last: Option<Instant>,
    sensors: Option<Sensors>,
    lights: Option<Lights>,
}

/// Milliseconds that the monitor and any background but the wave take to appear.
const SOFT_ENTRANCE_MS: f64 = 1600.0;

impl Renderer {
    fn new(motion: &Motion) -> Result<Self> {
        Ok(match motion {
            Motion::Wave(_) => Self::Wave(wave::renderer::Renderer::new()?),
            Motion::Tunnel(_) => Self::Tunnel(film::Renderer::new()?),
            Motion::Drift(_) => Self::Drift(film::Renderer::new()?),
            Motion::City(_) => Self::City(film::Renderer::new()?),
            Motion::Cycle(_) => Self::Cycle(Box::new(cycle::renderer::Renderer::new()?)),
        })
    }

    fn device(&self) -> &ID3D11Device {
        match self {
            Self::Wave(r) => &r.device,
            Self::Tunnel(r) => &r.device,
            Self::Drift(r) => &r.device,
            Self::City(r) => &r.device,
            Self::Cycle(r) => &r.device,
        }
    }
}

/// Each time the bars, or the flight over the city, start somewhere else.
fn seed() -> u32 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    now.map_or(1, |t| t.as_millis() as u32)
}

/// The colour of the monitor. `wave` is how much of the wave there is on screen.
fn accent(settings: &Settings, wave: f64) -> widget::Accent {
    let wave = if settings.look.month == DRIFT { 0.0 } else { wave };
    // In steps, because each one is drawn again.
    let k = (wave * 24.0).round() as f32 / 24.0;
    std::array::from_fn(|i| widget::CYAN[i] + (widget::WHITE[i] - widget::CYAN[i]) * k)
}

fn run(shared: &Shared) {
    let settings = &shared.settings;
    let mut clock = Clock {
        motion: match settings.background {
            first if shared.turn > 0.0 => {
                Motion::Cycle(Box::new(Cycle::new(first, shared.turn, settings.clock, seed())))
            }
            Background::Wave => Motion::Wave(Box::default()),
            Background::Tunnel => Motion::Tunnel(Tunnel::new(seed())),
            Background::Drift => Motion::Drift(Box::new(World::new(seed(), settings.clock))),
            Background::City => Motion::City(City::new(seed())),
        },
        time: 0.0,
        entrance: 0.0,
        last: None,
        sensors: settings.monitor.then(Sensors::start),
        lights: settings.lights.then(Lights::start),
    };
    let mut restarts = 0;
    loop {
        let started = Instant::now();
        let Err(error) = play(shared, &mut clock) else {
            return;
        };
        // After a driver update or crash Windows asks programs to create everything again.
        if started.elapsed() > Duration::from_secs(60) {
            restarts = 0;
        }
        let lost = [
            DXGI_ERROR_DEVICE_REMOVED,
            DXGI_ERROR_DEVICE_RESET,
            DXGI_ERROR_DEVICE_HUNG,
        ];
        if !lost.contains(&error.code()) || shared.frames.load(Relaxed) == 0 || restarts == 5 {
            *shared.error.lock().unwrap() = format!("Direct3D: {error}");
            notify(shared, false);
            return;
        }
        restarts += 1;
        clock.last = None;
        wait(shared, None, 1000);
    }
}

fn notify(shared: &Shared, ready: bool) {
    let owner = HWND(shared.owner as *mut _);
    let _ = unsafe { PostMessageW(Some(owner), WM_PLAYER, WPARAM(shared.id), LPARAM(ready as isize)) };
}

/// Waits for `handle` or until something changes, at most `ms` milliseconds.
fn wait(shared: &Shared, handle: Option<HANDLE>, ms: u32) {
    let handles = [shared.wake, handle.unwrap_or(shared.wake)];
    let count = if handle.is_some() { 2 } else { 1 };
    unsafe { WaitForMultipleObjects(&handles[..count], false, ms) };
}

fn play(shared: &Shared, clock: &mut Clock) -> Result<()> {
    let window = HWND(shared.window as *mut _);
    let mut renderer = Renderer::new(&clock.motion)?;
    let mut size = shared.size.load(Relaxed);
    let (chain, flags) = swap_chain(&renderer, window, size)?;
    // Signals when Windows is ready for another frame, so each one is as recent as possible.
    let frame_ready = match chain.cast::<IDXGISwapChain2>() {
        Ok(chain) if flags.0 & DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT.0 != 0 => unsafe {
            chain.SetMaximumFrameLatency(1)?;
            Some(Handle(chain.GetFrameLatencyWaitableObject()))
        },
        _ => None,
    };
    let wave = |motion: &Motion| match motion {
        Motion::Wave(_) => 1.0,
        Motion::Cycle(cycle) => cycle.wave(),
        _ => 0.0,
    };
    let first = accent(&shared.settings, wave(&clock.motion));
    // Without Direct2D the background still works.
    let mut widget = clock
        .sensors
        .as_ref()
        .and_then(|_| Widget::new(renderer.device(), first).ok());
    let mut eye: Option<Eye> = None;
    let timer = Timer::new()?;
    let mut pace = Pace::new(shared.settings.look.fps, refresh_rate(window));
    let mut deadline: Option<Instant> = None;
    let mut output: Option<ID3D11Texture2D> = None;

    loop {
        if shared.stop.load(Relaxed) {
            return Ok(());
        }
        let wanted = shared.size.load(Relaxed);
        // Nothing to draw while paused or minimized: sleep until something changes.
        if shared.paused.load(Relaxed) || wanted >> 32 == 0 || wanted as u32 == 0 {
            clock.last = None;
            deadline = None;
            wait(shared, None, INFINITE);
            continue;
        }
        if wanted != size {
            output = None;
            if let Some(widget) = &mut widget {
                widget.release();
            }
            let (w, h) = ((wanted >> 32) as u32, wanted as u32);
            unsafe { chain.ResizeBuffers(0, w, h, DXGI_FORMAT_UNKNOWN, flags)? };
            size = wanted;
        }
        if shared.display.swap(false, Relaxed) {
            pace = Pace::new(shared.settings.look.fps, refresh_rate(window));
        }
        if let Some(until) = deadline {
            let left = until.saturating_duration_since(Instant::now());
            if !left.is_zero() {
                timer.wait(shared, left);
                continue;
            }
        }
        if let Some(handle) = &frame_ready {
            unsafe { WaitForSingleObject(handle.0, 1000) };
        }

        let now = Instant::now();
        let elapsed = clock.last.map_or(0.0, |last| (now - last).as_secs_f64());
        clock.last = Some(now);
        clock.time += elapsed.min(0.1);
        clock.entrance = (clock.entrance + elapsed * 1000.0).min(ENTRANCE_MS);
        deadline = Some(pace.next(deadline, now));

        if output.is_none() {
            output = Some(unsafe { chain.GetBuffer(0)? });
        }
        let output = output.as_ref().unwrap();
        let pixels = ((size >> 32) as u32, size as u32);
        let settings = &shared.settings;
        match (&mut renderer, &mut clock.motion) {
            (Renderer::Wave(renderer), Motion::Wave(spline)) => {
                let (fade, reveal) = entrance(clock.entrance);
                let scene = Scene {
                    shade: shade(&settings.look, hour()),
                    time: clock.time,
                    fade,
                    reveal,
                    particles: settings.look.particles,
                    scale: shared.dpi.load(Relaxed) as f32 / 96.0,
                };
                renderer.draw(&scene, spline, output, pixels)?;
            }
            (Renderer::Tunnel(renderer), Motion::Tunnel(tunnel)) => {
                tunnel.advance(elapsed.min(0.1));
                let fade = ease(clock.entrance / SOFT_ENTRANCE_MS);
                renderer.draw(&tunnel.moment(fade, pixels), output, pixels, pace.period)?;
            }
            (Renderer::Drift(renderer), Motion::Drift(world)) => {
                world.advance(elapsed.min(0.1));
                let fade = ease(clock.entrance / SOFT_ENTRANCE_MS);
                renderer.draw(&world.moment(hour(), fade, pixels), output, pixels, pace.period)?;
            }
            (Renderer::City(renderer), Motion::City(city)) => {
                city.advance(elapsed.min(0.1));
                let fade = ease(clock.entrance / SOFT_ENTRANCE_MS);
                let moment = city.moment(night(&settings.look, hour()), fade, pixels);
                renderer.draw(&moment, output, pixels, pace.period)?;
            }
            (Renderer::Cycle(renderer), Motion::Cycle(cycle)) => {
                cycle.advance(elapsed.min(0.1), hour());
                let (fade, reveal) = match cycle.stage() {
                    Stage::Wave => entrance(clock.entrance),
                    _ => (ease(clock.entrance / SOFT_ENTRANCE_MS), 1.0),
                };
                let view = View {
                    look: &settings.look,
                    hour: hour(),
                    size: pixels,
                    period: pace.period,
                    fade,
                    reveal,
                    scale: shared.dpi.load(Relaxed) as f32 / 96.0,
                };
                renderer.draw(cycle, &view, output)?;
            }
            _ => unreachable!("the renderer is made for the motion"),
        }
        // Before the monitor, which is not part of the background.
        if let Some(lights) = &clock.lights {
            if eye.as_ref().is_none_or(|e| e.size() != pixels) {
                eye = Eye::new(renderer.device(), pixels).ok();
            }
            if let Some(frame) = eye.as_mut().and_then(|e| e.look(output)) {
                lights.show(frame);
            }
        }
        if let (Some(monitor), Some(sensors)) = (&mut widget, &clock.sensors) {
            monitor.accent = accent(settings, wave(&clock.motion));
            let corner = shared.corner.load(Relaxed);
            let drawn = monitor.draw(
                output,
                ((corner >> 32) as f32, corner as u32 as f32),
                // Large screens at 100 % would leave it too small to read from afar.
                (shared.dpi.load(Relaxed) as f32 / 96.0).max(pixels.1 as f32 / 1152.0),
                &sensors.latest(),
                elapsed.min(0.1),
                ease(clock.entrance / SOFT_ENTRANCE_MS) as f32,
            );
            // The background goes on without it. If the graphics card is gone, Present tells, and
            // everything starts again.
            if drawn.is_err() {
                widget = None;
            }
        }
        let shown = unsafe { chain.Present(pace.interval, DXGI_PRESENT(0)) };
        shown.ok()?;
        if shared.frames.fetch_add(1, Relaxed) == 0 {
            notify(shared, true);
        }
        // The screen is off or locked, and Present no longer waits for it.
        if shown == DXGI_STATUS_OCCLUDED {
            wait(shared, None, 250);
            deadline = None;
        }
    }
}

fn swap_chain(renderer: &Renderer, window: HWND, size: u64) -> Result<(IDXGISwapChain1, DXGI_SWAP_CHAIN_FLAG)> {
    let factory: IDXGIFactory2 = unsafe { renderer.device().cast::<IDXGIDevice>()?.GetAdapter()?.GetParent()? };
    let create = |effect, buffers, flags: DXGI_SWAP_CHAIN_FLAG| unsafe {
        let desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: (size >> 32).max(1) as u32,
            Height: (size as u32).max(1),
            Format: FORMAT,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: buffers,
            Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: effect,
            AlphaMode: DXGI_ALPHA_MODE_IGNORE,
            Flags: flags.0 as u32,
            ..Default::default()
        };
        factory
            .CreateSwapChainForHwnd(renderer.device(), window, &desc, None, None)
            .map(|chain| (chain, flags))
    };
    // Flip hands the frame to Windows without copying it. The other is for systems that refuse it.
    let result = create(
        DXGI_SWAP_EFFECT_FLIP_DISCARD,
        2,
        DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT,
    )
    .or_else(|_| create(DXGI_SWAP_EFFECT_DISCARD, 1, DXGI_SWAP_CHAIN_FLAG(0)))?;
    let _ = unsafe { factory.MakeWindowAssociation(window, DXGI_MWA_NO_ALT_ENTER | DXGI_MWA_NO_WINDOW_CHANGES) };
    Ok(result)
}

/// When to draw each frame.
#[derive(Debug, PartialEq)]
struct Pace {
    /// Screen refreshes per frame.
    interval: u32,
    /// Seconds per frame.
    period: f64,
    /// The screen's own rate sets the pace.
    even: bool,
}

impl Pace {
    fn new(fps: u32, refresh: f64) -> Self {
        let refresh = if refresh > 1.0 { refresh } else { 60.0 };
        if fps == 0 || refresh <= fps as f64 * 1.03 {
            return Self {
                interval: 1,
                period: 1.0 / refresh,
                even: true,
            };
        }
        // 60 on a 120 Hz screen is one frame every two refreshes.
        let ratio = refresh / fps as f64;
        let interval = ratio.round();
        if interval <= 4.0 && (ratio / interval - 1.0).abs() < 0.03 {
            return Self {
                interval: interval as u32,
                period: interval / refresh,
                even: true,
            };
        }
        Self {
            interval: 1,
            period: 1.0 / fps as f64,
            even: false,
        }
    }

    fn next(&self, deadline: Option<Instant>, now: Instant) -> Instant {
        let period = Duration::from_secs_f64(self.period);
        if self.even {
            // Present already waits. This only stops a runaway if some day it does not.
            return now + period.mul_f64(0.6);
        }
        deadline.map_or(now + period, |d| (d + period).max(now + period / 2))
    }
}

fn refresh_rate(window: HWND) -> f64 {
    unsafe {
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        let mut mode = DEVMODEW {
            dmSize: size_of::<DEVMODEW>() as u16,
            ..Default::default()
        };
        let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTOPRIMARY);
        let known = GetMonitorInfoW(monitor, &mut info.monitorInfo).as_bool()
            && EnumDisplaySettingsW(
                windows::core::PCWSTR(info.szDevice.as_ptr()),
                ENUM_CURRENT_SETTINGS,
                &mut mode,
            )
            .as_bool();
        if known { mode.dmDisplayFrequency as f64 } else { 0.0 }
    }
}

fn hour() -> f64 {
    let now = unsafe { GetLocalTime() };
    now.wHour as f64 + now.wMinute as f64 / 60.0
}

struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Precise waits without raising the timer rate of the whole system.
struct Timer(Handle);

impl Timer {
    fn new() -> Result<Self> {
        unsafe {
            let access = TIMER_ALL_ACCESS.0;
            CreateWaitableTimerExW(None, None, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, access)
                // Before Windows 10 1803.
                .or_else(|_| CreateWaitableTimerExW(None, None, 0, access))
                .map(|h| Self(Handle(h)))
        }
    }

    fn wait(&self, shared: &Shared, time: Duration) {
        let due = -((time.as_nanos() / 100) as i64).max(1);
        if unsafe { SetWaitableTimer(self.0.0, &due, 0, None, None, false) }.is_ok() {
            wait(shared, Some(self.0.0), 1000);
        } else {
            wait(shared, None, time.as_millis() as u32);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Pace;

    #[test]
    fn pace_follows_the_screen() {
        let pace = |fps, hz| {
            let p = Pace::new(fps, hz);
            (p.interval, (1.0 / p.period).round() as u32, p.even)
        };
        assert_eq!(pace(60, 60.0), (1, 60, true));
        assert_eq!(pace(60, 59.0), (1, 59, true));
        assert_eq!(pace(30, 60.0), (2, 30, true));
        assert_eq!(pace(60, 120.0), (2, 60, true));
        assert_eq!(pace(0, 165.0), (1, 165, true));
        assert_eq!(pace(60, 144.0), (1, 60, false));
        assert_eq!(pace(60, 75.0), (1, 60, false));
        assert_eq!(pace(30, 240.0), (1, 30, false));
        assert_eq!(pace(60, 0.0), (1, 60, true));
    }
}
