//! Draws frames at fixed moments without a window, to compare them with the original.
//! Usage: capture <folder> <width> <height>, with one job per line in <folder>/jobs.txt:
//! name month environment particles hour time fade reveal scale
//! Writes <name>.bgra. The frames before each one run at 60 per second, as in the original.
#[cfg(windows)]
fn main() {
    use axi::gpu::FORMAT;
    use axi::wave::{
        look::{ENVIRONMENTS, Look, shade},
        renderer::{Renderer, Scene},
        spline::Spline,
    };
    use windows::Win32::Graphics::{Direct3D11::*, Dxgi::Common::DXGI_SAMPLE_DESC};

    let args: Vec<String> = std::env::args().collect();
    let dir = std::path::Path::new(&args[1]);
    let size: (u32, u32) = (args[2].parse().unwrap(), args[3].parse().unwrap());
    let mut renderer = Renderer::new().unwrap();
    let desc = D3D11_TEXTURE2D_DESC {
        Width: size.0,
        Height: size.1,
        MipLevels: 1,
        ArraySize: 1,
        Format: FORMAT,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        ..Default::default()
    };
    let staging = D3D11_TEXTURE2D_DESC {
        Usage: D3D11_USAGE_STAGING,
        CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
        ..desc
    };
    let (mut output, mut read) = (None, None);
    unsafe {
        renderer.device.CreateTexture2D(&desc, None, Some(&mut output)).unwrap();
        renderer
            .device
            .CreateTexture2D(&staging, None, Some(&mut read))
            .unwrap();
    }
    let (output, read) = (output.unwrap(), read.unwrap());
    let mut field = vec![0.0; 256 * 64].try_into().unwrap();

    for line in std::fs::read_to_string(dir.join("jobs.txt")).unwrap().lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        let number = |i: usize| f[i].parse::<f64>().unwrap();
        let look = Look {
            month: number(1) as u32,
            environment: ENVIRONMENTS.iter().position(|e| *e == f[2]).unwrap(),
            particles: f[3] == "1",
            fps: 60,
        };
        let mut spline = Spline::new();
        for back in (1..60).rev() {
            spline.write((number(5) - back as f64 / 60.0) * 0.7, &mut field);
        }
        let scene = Scene {
            shade: shade(&look, number(4)),
            time: number(5),
            fade: number(6),
            reveal: number(7),
            particles: look.particles,
            scale: number(8) as f32,
        };
        renderer.draw(&scene, &mut spline, &output, size).unwrap();
        let mut pixels = vec![0u8; (size.0 * size.1 * 4) as usize];
        unsafe {
            renderer.context.CopyResource(&read, &output);
            let mut map = D3D11_MAPPED_SUBRESOURCE::default();
            renderer
                .context
                .Map(&read, 0, D3D11_MAP_READ, 0, Some(&mut map))
                .unwrap();
            for (y, row) in pixels.chunks_exact_mut(size.0 as usize * 4).enumerate() {
                let from = map.pData.byte_add(y * map.RowPitch as usize).cast::<u8>();
                row.copy_from_slice(std::slice::from_raw_parts(from, row.len()));
            }
            renderer.context.Unmap(&read, 0);
        }
        std::fs::write(dir.join(f[0]).with_extension("bgra"), pixels).unwrap();
    }
}

#[cfg(not(windows))]
fn main() {}
