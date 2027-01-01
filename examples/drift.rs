//! Draws Deriva or the data city without a window on each graphics card, to measure them and to
//! look at them.
//! Usage: drift <width> <height> <seconds> <folder> [drift|clock|city|night] [fps] [start]
//! Runs at `fps` frames per second (60), as in the program, from `start` seconds of animation (20),
//! and writes the last one to <folder>/<n>.bgra.
#[cfg(windows)]
fn main() -> windows::core::Result<()> {
    use axi::{city::City, drift::world::World};

    let args: Vec<String> = std::env::args().collect();
    let number = |i: usize, or: f64| args.get(i).map_or(or, |a| a.parse().unwrap());
    let size = (number(1, 0.0) as u32, number(2, 0.0) as u32);
    let kind = args.get(5).map_or("drift", |a| a.as_str());
    let (fps, from) = (number(6, 60.0), number(7, 20.0));
    let job = Job {
        size,
        seconds: number(3, 0.0),
        folder: &args[4],
        period: 1.0 / fps,
    };
    if let "city" | "night" = kind {
        let night = if kind == "night" { 1.0 } else { 0.0 };
        job.run(
            || City::at(from),
            |city, dt| {
                city.advance(dt);
                city.moment(night, 1.0, size)
            },
        )
    } else {
        let start = || {
            let mut world = World::new(7, kind == "clock");
            world.advance(from);
            world
        };
        job.run(start, |world, dt| {
            world.advance(dt);
            world.moment(16.6, 1.0, size)
        })
    }
}

#[cfg(windows)]
struct Job<'a> {
    size: (u32, u32),
    seconds: f64,
    folder: &'a str,
    period: f64,
}

#[cfg(windows)]
impl Job<'_> {
    fn run<W, M: axi::film::Moment>(
        &self,
        start: impl Fn() -> W,
        next: impl Fn(&mut W, f64) -> M,
    ) -> windows::core::Result<()> {
        use std::time::{Duration, Instant};

        use axi::{
            film::Renderer,
            gpu::{FORMAT, made},
        };
        use windows::Win32::{
            Foundation::HMODULE,
            Graphics::{
                Direct3D::*,
                Direct3D11::*,
                Dxgi::{Common::DXGI_SAMPLE_DESC, *},
            },
        };

        let size = self.size;
        let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1()? };
        for n in 0.. {
            let Ok(adapter) = (unsafe { factory.EnumAdapters1(n) }) else {
                break;
            };
            let about = unsafe { adapter.GetDesc1()? };
            if about.VendorId == 0x1414 {
                continue; // The software renderer of Windows.
            }
            let (mut device, mut context) = (None, None);
            unsafe {
                D3D11CreateDevice(
                    &adapter,
                    D3D_DRIVER_TYPE_UNKNOWN,
                    HMODULE::default(),
                    D3D11_CREATE_DEVICE_SINGLETHREADED,
                    Some(&[D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_10_0]),
                    D3D11_SDK_VERSION,
                    Some(&mut device),
                    None,
                    Some(&mut context),
                )?
            };
            let (device, context) = (device.unwrap(), context.unwrap());
            let desc = D3D11_TEXTURE2D_DESC {
                Width: size.0,
                Height: size.1,
                MipLevels: 1,
                ArraySize: 1,
                Format: FORMAT,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32,
                ..Default::default()
            };
            let staging = D3D11_TEXTURE2D_DESC {
                Usage: D3D11_USAGE_STAGING,
                BindFlags: 0,
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                ..desc
            };
            let output = made(|o| unsafe { device.CreateTexture2D(&desc, None, Some(o)) })?;
            let read = made(|o| unsafe { device.CreateTexture2D(&staging, None, Some(o)) })?;
            let mut renderer = Renderer::with(device, context.clone())?;
            let mut world = start();
            let period = Duration::from_secs_f64(self.period);
            let began = Instant::now();
            let (mut due, mut busy, mut frames) = (began, Duration::ZERO, 0);
            while began.elapsed().as_secs_f64() < self.seconds {
                let now = Instant::now();
                let moment = next(&mut world, self.period);
                renderer.draw(&moment, &output, size, self.period)?;
                unsafe { context.Flush() };
                busy += now.elapsed();
                frames += 1;
                due = (due + period).max(Instant::now());
                std::thread::sleep(due.saturating_duration_since(Instant::now()));
            }
            println!(
                "{}: detail {}, GPU {:.2} ms and CPU {:.3} ms per frame, {frames} frames",
                String::from_utf16_lossy(&about.Description).trim_end_matches('\0'),
                renderer.detail(),
                renderer.time,
                busy.as_secs_f64() * 1000.0 / frames as f64,
            );
            let mut pixels = Vec::with_capacity((size.0 * size.1 * 4) as usize);
            unsafe {
                context.CopyResource(&read, &output);
                let mut map = D3D11_MAPPED_SUBRESOURCE::default();
                context.Map(&read, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
                for y in 0..size.1 as usize {
                    let row = map.pData.byte_add(y * map.RowPitch as usize).cast::<u8>();
                    pixels.extend_from_slice(std::slice::from_raw_parts(row, size.0 as usize * 4));
                }
                context.Unmap(&read, 0);
            }
            std::fs::write(format!("{}/{n}.bgra", self.folder), pixels).unwrap();
        }
        Ok(())
    }
}

#[cfg(not(windows))]
fn main() {}
