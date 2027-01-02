//! Takes a tiny copy of what is on screen. The graphics card shrinks it, and it is read some
//! frames later, so neither of them waits for the other.

use std::time::{Duration, Instant};

use windows::{
    Win32::Graphics::{Direct3D11::*, Dxgi::Common::*},
    core::{Interface, Result},
};

use super::Frame;
use crate::gpu::{FORMAT, made};

/// Lights change this often. More would not be seen, and some devices cannot follow.
const EVERY: Duration = Duration::from_millis(50);
/// The copy is at most this wide.
const WIDTH: u32 = 40;

pub struct Eye {
    context: ID3D11DeviceContext,
    size: (u32, u32),
    /// The screen and its smaller and smaller versions.
    levels: ID3D11Texture2D,
    view: ID3D11ShaderResourceView,
    level: u32,
    small: (u32, u32),
    /// Where the processor can read the small one.
    shelf: ID3D11Texture2D,
    waiting: bool,
    next: Instant,
}

impl Eye {
    pub fn new(device: &ID3D11Device, size: (u32, u32)) -> Result<Self> {
        let at = |level: u32| ((size.0 >> level).max(1), (size.1 >> level).max(1));
        let level = (0..16).find(|&l| at(l).0 <= WIDTH).unwrap_or(0);
        let small = at(level);
        let desc = D3D11_TEXTURE2D_DESC {
            Width: size.0,
            Height: size.1,
            MipLevels: level + 1,
            ArraySize: 1,
            Format: FORMAT,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BindFlags: (D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE).0 as u32,
            MiscFlags: D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32,
            ..Default::default()
        };
        let shelf = D3D11_TEXTURE2D_DESC {
            Width: small.0,
            Height: small.1,
            MipLevels: 1,
            Usage: D3D11_USAGE_STAGING,
            BindFlags: 0,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            MiscFlags: 0,
            ..desc
        };
        unsafe {
            let levels = made(|o| device.CreateTexture2D(&desc, None, Some(o)))?;
            Ok(Self {
                context: device.GetImmediateContext()?,
                size,
                view: made(|o| device.CreateShaderResourceView(&levels, None, Some(o)))?,
                levels,
                level,
                small,
                shelf: made(|o| device.CreateTexture2D(&shelf, None, Some(o)))?,
                waiting: false,
                next: Instant::now(),
            })
        }
    }

    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    /// Call it with each frame. Gives a copy when there is a new one.
    pub fn look(&mut self, output: &ID3D11Texture2D) -> Option<Frame> {
        let seen = if self.waiting { self.read() } else { None };
        let now = Instant::now();
        if !self.waiting && now >= self.next {
            self.next = now + EVERY;
            unsafe {
                self.context
                    .CopySubresourceRegion(&self.levels, 0, 0, 0, 0, output, 0, None);
                self.context.GenerateMips(&self.view);
                self.context
                    .CopySubresourceRegion(&self.shelf, 0, 0, 0, 0, &self.levels, self.level, None);
            }
            self.waiting = true;
        }
        seen
    }

    fn read(&mut self) -> Option<Frame> {
        let mut map = D3D11_MAPPED_SUBRESOURCE::default();
        let shelf: ID3D11Resource = self.shelf.cast().ok()?;
        let flags = D3D11_MAP_FLAG_DO_NOT_WAIT.0 as u32;
        // An error means that it is not ready yet. If the card is gone, Present tells.
        unsafe { self.context.Map(&shelf, 0, D3D11_MAP_READ, flags, Some(&mut map)) }.ok()?;
        self.waiting = false;
        let (w, h) = (self.small.0 as usize, self.small.1 as usize);
        let mut pixels = Vec::with_capacity(w * h);
        for y in 0..h {
            let row =
                unsafe { std::slice::from_raw_parts(map.pData.cast::<u8>().add(y * map.RowPitch as usize), w * 4) };
            pixels.extend(
                row.as_chunks::<4>()
                    .0
                    .iter()
                    .map(|p| [p[2], p[1], p[0]].map(|v| v as f32 / 255.0)),
            );
        }
        unsafe { self.context.Unmap(&shelf, 0) };
        Some(Frame { size: (w, h), pixels })
    }
}
