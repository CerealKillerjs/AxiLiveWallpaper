//! Draws Deriva and the data city with Direct3D 11: the scene, its depth of field, a glow and the
//! film grain.

mod meter;

use std::marker::PhantomData;

use windows::{
    Win32::Graphics::{Direct3D::*, Direct3D11::*, Dxgi::Common::*},
    core::Result,
};

use crate::gpu::{self, made, write_rows};
use meter::Meter;

/// How much work goes into each frame. Slower graphics cards draw the scene smaller.
pub struct Detail {
    /// The scene has this many times fewer pixels across.
    pub divide: u32,
    /// Index in `SCENES`.
    pub scene: usize,
    /// A finer blur.
    pub fine: bool,
}

/// What the shaders of a scene need in each frame. Its first four rows are the ones of
/// `cbuffer Moment` in drift.hlsl, which has the steps that all the scenes share.
pub trait Moment: Copy {
    /// Compiled pixel shaders.
    const SCENES: &[&[u8]];
    /// From the finest to the lightest.
    const DETAILS: &[Detail];
    /// The size of the texture being drawn goes here.
    fn target(&mut self) -> &mut [f32; 4];
}

/// The part of the time between frames that the wallpaper may keep the graphics card busy.
const SHARE: f64 = 0.3;

struct Target {
    size: (u32, u32),
    view: ID3D11RenderTargetView,
    read: ID3D11ShaderResourceView,
}

struct Targets {
    size: (u32, u32),
    scene: Target,
    lens: Target,
    glow: [Target; 2],
}

struct Pass {
    vertex: ID3D11VertexShader,
    scene: Vec<ID3D11PixelShader>,
    /// Light and fine.
    lens: [ID3D11PixelShader; 2],
    glow: [ID3D11PixelShader; 2],
    last: ID3D11PixelShader,
}

pub struct Renderer<M> {
    pub device: ID3D11Device,
    pub context: ID3D11DeviceContext,
    pass: Pass,
    constants: ID3D11Buffer,
    targets: Option<Targets>,
    /// Index in `M::DETAILS`.
    detail: usize,
    meter: Meter,
    /// It has checked its speed at least once with this detail.
    settled: bool,
    /// Milliseconds the graphics card took per frame, the last time it was measured.
    pub time: f64,
    moment: PhantomData<M>,
}

/// A compiled shader, as bytes.
macro_rules! shader {
    ($name:literal) => {
        include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/shaders/", $name, ".cso"))
    };
}
pub(crate) use shader;

impl<M: Moment> Renderer<M> {
    pub fn new() -> Result<Self> {
        let (device, context) = gpu::device()?;
        Self::with(device, context)
    }

    pub fn with(device: ID3D11Device, context: ID3D11DeviceContext) -> Result<Self> {
        let d = &device;
        let pixel = |code: &[u8]| made(|o| unsafe { d.CreatePixelShader(code, None, Some(o)) });
        unsafe {
            let pass = Pass {
                vertex: made(|o| d.CreateVertexShader(shader!("DriftVS"), None, Some(o)))?,
                scene: M::SCENES.iter().map(|code| pixel(code)).collect::<Result<_>>()?,
                lens: [pixel(shader!("DriftLensLightPS"))?, pixel(shader!("DriftLensPS"))?],
                glow: [pixel(shader!("DriftBloomXPS"))?, pixel(shader!("DriftBloomYPS"))?],
                last: pixel(shader!("DriftFinalPS"))?,
            };
            let constants = gpu::constants::<M>(d)?;
            let sampler = gpu::linear_sampler(d)?;
            context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            context.VSSetShader(&pass.vertex, None);
            context.PSSetConstantBuffers(0, Some(&[Some(constants.clone())]));
            context.PSSetSamplers(0, Some(&[Some(sampler)]));
            Ok(Self {
                meter: Meter::new(d)?,
                pass,
                constants,
                targets: None,
                detail: 0,
                settled: false,
                time: 0.0,
                moment: PhantomData,
                device,
                context,
            })
        }
    }

    /// 0 is the finest.
    pub fn detail(&self) -> usize {
        self.detail
    }

    /// Draws one frame into `output`, a texture of `size` pixels. `period` is the time between
    /// frames in seconds, to choose a detail that this graphics card can afford.
    pub fn draw(&mut self, moment: &M, output: &ID3D11Texture2D, size: (u32, u32), period: f64) -> Result<()> {
        self.choose_detail(period * 1000.0 * SHARE);
        let detail = &M::DETAILS[self.detail];
        if self.targets.as_ref().is_none_or(|t| t.size != size) {
            // Free the old ones first, so both never take up memory at once.
            self.targets = None;
            self.targets = Some(Targets::new(&self.device, size, detail.divide)?);
        }
        let view = made(|o| unsafe { self.device.CreateRenderTargetView(output, None, Some(o)) })?;
        self.meter.begin(&self.context);
        let t = self.targets.as_ref().unwrap();
        let steps = [
            (
                &self.pass.scene[detail.scene],
                &t.scene.view,
                t.scene.size,
                [None, None],
            ),
            (
                &self.pass.lens[detail.fine as usize],
                &t.lens.view,
                t.lens.size,
                [Some(&t.scene), None],
            ),
            (
                &self.pass.glow[0],
                &t.glow[0].view,
                t.glow[0].size,
                [Some(&t.lens), None],
            ),
            (
                &self.pass.glow[1],
                &t.glow[1].view,
                t.glow[1].size,
                [Some(&t.glow[0]), None],
            ),
            (&self.pass.last, &view, size, [Some(&t.lens), Some(&t.glow[1])]),
        ];
        let c = &self.context;
        for (shader, to, (w, h), from) in steps {
            let mut moment = *moment;
            *moment.target() = [w as f32, h as f32, 0.0, 0.0];
            unsafe {
                write_rows(c, (&self.constants).into(), &[moment], 1)?;
                // A texture cannot be read and drawn at once.
                c.PSSetShaderResources(0, Some(&[None, None]));
                c.OMSetRenderTargets(Some(&[Some(to.clone())]), None);
                c.PSSetShaderResources(0, Some(&from.map(|t| t.map(|t| t.read.clone()))));
                c.RSSetViewports(Some(&[D3D11_VIEWPORT {
                    Width: w as f32,
                    Height: h as f32,
                    MaxDepth: 1.0,
                    ..Default::default()
                }]));
                c.PSSetShader(shader, None);
                c.Draw(3, 0);
            }
        }
        // The window cannot change its size while something holds its picture.
        unsafe { c.OMSetRenderTargets(None, None) };
        self.meter.end(&self.context);
        Ok(())
    }

    fn choose_detail(&mut self, budget: f64) {
        // Quick at the start, while the picture is still dark.
        let Some(time) = self.meter.take(if self.settled { 120 } else { 12 }) else {
            return;
        };
        self.time = time;
        let last = M::DETAILS.len() - 1;
        let wanted = match time / budget {
            r if r > 5.0 => self.detail + 3,
            r if r > 2.0 => self.detail + 2,
            r if r > 1.0 => self.detail + 1,
            // No detail costs five times the next one, so this does not go back and forth.
            r if r < 0.2 => self.detail.saturating_sub(1),
            _ => self.detail,
        }
        .min(last);
        self.settled = wanted == self.detail;
        if wanted != self.detail {
            self.detail = wanted;
            self.targets = None;
            self.meter.restart();
        }
    }
}

impl Targets {
    fn new(device: &ID3D11Device, size: (u32, u32), divide: u32) -> Result<Self> {
        let target = |divide: u32| -> Result<Target> {
            let size = (size.0.div_ceil(divide), size.1.div_ceil(divide));
            let desc = D3D11_TEXTURE2D_DESC {
                Width: size.0,
                Height: size.1,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_R16G16B16A16_FLOAT,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BindFlags: (D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE).0 as u32,
                ..Default::default()
            };
            unsafe {
                let texture = made(|o| device.CreateTexture2D(&desc, None, Some(o)))?;
                Ok(Target {
                    size,
                    view: made(|o| device.CreateRenderTargetView(&texture, None, Some(o)))?,
                    read: made(|o| device.CreateShaderResourceView(&texture, None, Some(o)))?,
                })
            }
        };
        Ok(Self {
            size,
            scene: target(divide)?,
            lens: target(divide)?,
            glow: [target(8)?, target(8)?],
        })
    }
}
