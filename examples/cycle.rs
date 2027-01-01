//! Draws the backgrounds that take turns, without a window, on each graphics card: to look at the
//! changes, to measure them, and to check that nothing jumps.
//! Usage: cycle <width> <height> <folder> [wave|tunnel|drift|city] [seconds] [seconds between pictures] [clock] [night]
//! Runs at 60 frames per second with 12 seconds between changes, and writes <folder>/<n>-<second>.bgra.
#[cfg(windows)]
fn main() -> windows::core::Result<()> {
    use std::time::{Duration, Instant};

    use axi::{
        cycle::{
            Cycle, Stage,
            renderer::{Renderer, View},
        },
        gpu::{FORMAT, made},
        settings::Background,
        wave::look::Look,
    };
    use windows::Win32::{
        Foundation::HMODULE,
        Graphics::{
            Direct3D::*,
            Direct3D11::*,
            Dxgi::{Common::DXGI_SAMPLE_DESC, *},
        },
    };

    const STEP: f64 = 1.0 / 60.0;
    let args: Vec<String> = std::env::args().collect();
    let number = |i: usize, or: f64| args.get(i).and_then(|a| a.parse().ok()).unwrap_or(or);
    let has = |name: &str| args.iter().any(|a| a == name);
    let size = (number(1, 1280.0) as u32, number(2, 720.0) as u32);
    let (w, h) = (size.0 as usize, size.1 as usize);
    let first = match args.get(4).map(|a| a.as_str()) {
        Some("tunnel") => Background::Tunnel,
        Some("drift") => Background::Drift,
        Some("city") => Background::City,
        _ => Background::Wave,
    };
    let (seconds, every) = (number(5, 76.0), number(6, 1.0));
    let look = Look {
        month: if has("purple") { 9 } else { 13 },
        environment: if has("night") { 4 } else { 2 },
        particles: has("dust"),
        fps: 60,
    };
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
        let began = Instant::now();
        let mut renderer = Renderer::with(device, context.clone())?;
        println!(
            "{}: ready in {:?}",
            String::from_utf16_lossy(&about.Description).trim_end_matches('\0'),
            began.elapsed()
        );
        let mut cycle = Cycle::new(first, 12.0, has("clock"), 21);
        let mut before: Vec<f32> = vec![];
        // Biggest change of a part of the picture from one frame to the next, and the longest frame.
        let (mut changes, mut stage, mut longest) = (vec![], "", Duration::ZERO);
        let mut starts = vec![];
        for frame in 0..(seconds / STEP) as usize {
            let now = Instant::now();
            cycle.advance(if frame == 0 { 0.0 } else { STEP }, 16.6);
            let view = View {
                look: &look,
                hour: 16.6,
                size,
                period: STEP,
                fade: 1.0,
                reveal: 1.0,
                scale: 1.0,
            };
            renderer.draw(&mut cycle, &view, &output)?;
            unsafe { context.Flush() };
            let busy = now.elapsed();
            let name = match cycle.stage() {
                Stage::Wave => "wave",
                Stage::ToTunnel(_) => "wave to tunnel",
                Stage::Tunnel(..) => "tunnel",
                Stage::ToDrift(_) => "tunnel to drift",
                Stage::Drift(..) => "drift",
                Stage::ToCity(_) => "drift to city",
                Stage::City(_) => "city",
                Stage::ToWave(_) => "city to wave",
            };
            if name != stage {
                starts.push((frame, name));
                stage = name;
                longest = Duration::ZERO;
            }
            longest = longest.max(busy);
            if frame % 60 == 50 {
                let (detail, time) = renderer.effort(cycle.stage());
                println!(
                    "{:5.1} s {name}: detail {detail}, GPU {time:.2} ms, longest frame for the CPU {longest:.1?}",
                    frame as f64 * STEP
                );
            }
            if has("quick") {
                std::thread::sleep(Duration::from_secs_f64(STEP).saturating_sub(now.elapsed()));
                continue;
            }
            let mut pixels = Vec::with_capacity(w * h * 4);
            unsafe {
                context.CopyResource(&read, &output);
                let mut map = D3D11_MAPPED_SUBRESOURCE::default();
                context.Map(&read, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
                for y in 0..h {
                    let row = map.pData.byte_add(y * map.RowPitch as usize).cast::<u8>();
                    pixels.extend_from_slice(std::slice::from_raw_parts(row, w * 4));
                }
                context.Unmap(&read, 0);
            }
            // The mean of each part hides the grain.
            const PARTS: usize = 40;
            let mut parts = vec![0f32; PARTS * PARTS];
            for (i, pixel) in pixels.as_chunks::<4>().0.iter().enumerate() {
                parts[i / w * PARTS / h * PARTS + i % w * PARTS / w] += pixel[1] as f32;
            }
            let count = (w * h) as f32 / (PARTS * PARTS) as f32;
            parts.iter_mut().for_each(|p| *p /= count);
            let most = parts
                .iter()
                .zip(&before)
                .map(|(a, b)| (a - b).abs())
                .fold(0.0, f32::max);
            changes.push(most);
            before = parts;
            let pace = (every / STEP) as usize;
            if frame % pace == 0 {
                let name = format!("{}/{n}-{:05.1}.bgra", args[3], frame as f64 * STEP);
                std::fs::write(name, pixels).unwrap();
            }
            // Gives the other thread the time that it has on a screen.
            if let Stage::Drift(_, Some(_)) | Stage::Tunnel(_, Some(_)) = cycle.stage() {
                std::thread::sleep(Duration::from_millis(2));
            }
        }
        for (frame, name) in starts.into_iter().skip(1) {
            if let (Some(near), Some(at)) = (changes.get(frame.saturating_sub(4)..frame + 5), changes.get(frame)) {
                println!("{name} starts at {frame}: {at:.2} of 255, around it {near:.2?}");
            }
        }
        let mut order: Vec<usize> = (0..changes.len()).collect();
        order.sort_by(|a, b| changes[*b].total_cmp(&changes[*a]));
        for i in order.into_iter().take(8) {
            println!("big change at {:.2} s: {:.2}", i as f64 * STEP, changes[i]);
        }
    }
    Ok(())
}

#[cfg(not(windows))]
fn main() {}
