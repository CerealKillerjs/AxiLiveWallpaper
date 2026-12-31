//! Draws Deriva without a window on each graphics card, to measure it and to look at it.
//! Usage: drift <width> <height> <seconds> <folder> [clock]
//! Runs at 60 frames per second, as in the program, and writes the last one to <folder>/<n>.bgra.
#[cfg(windows)]
fn main() -> windows::core::Result<()> {
    use std::time::{Duration, Instant};

    use axi::{
        drift::{renderer::Renderer, world::World},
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

    let args: Vec<String> = std::env::args().collect();
    let size: (u32, u32) = (args[1].parse().unwrap(), args[2].parse().unwrap());
    let seconds: f64 = args[3].parse().unwrap();
    let clock = args.get(5).is_some_and(|a| a == "clock");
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
        let mut world = World::new(7, clock);
        world.advance(20.0);
        let period = Duration::from_secs_f64(1.0 / 60.0);
        let start = Instant::now();
        let (mut next, mut busy, mut frames) = (start, Duration::ZERO, 0);
        while start.elapsed().as_secs_f64() < seconds {
            let began = Instant::now();
            world.advance(period.as_secs_f64());
            let moment = world.moment(16.6, 1.0, size);
            renderer.draw(&moment, &output, size, period.as_secs_f64())?;
            unsafe { context.Flush() };
            busy += began.elapsed();
            frames += 1;
            next = (next + period).max(Instant::now());
            std::thread::sleep(next.saturating_duration_since(Instant::now()));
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
        std::fs::write(format!("{}/{n}.bgra", args[4]), pixels).unwrap();
    }
    Ok(())
}

#[cfg(not(windows))]
fn main() {}
