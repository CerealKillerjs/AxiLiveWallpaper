//! Draws Deriva with Direct3D 11: the scene, its depth of field, a glow and the film grain.

use windows::{
    Win32::Graphics::{Direct3D::*, Direct3D11::*, Dxgi::Common::*},
    core::Result,
};

use super::{meter::Meter, world::Moment};
use crate::gpu::{self, made, write_rows};

/// How much work goes into each frame. Slower graphics cards draw the scene smaller.
struct Detail {
    /// The scene has this many times fewer pixels across.
    divide: u32,
    /// Two looks per pixel, and a finer blur.
    fine: bool,
}

const DETAILS: [Detail; 4] = [
    Detail { divide: 2, fine: true },
    Detail { divide: 2, fine: false },
    Detail { divide: 3, fine: false },
    Detail { divide: 4, fine: false },
];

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
    /// Light and fine.
    scene: [ID3D11PixelShader; 2],
    lens: [ID3D11PixelShader; 2],
    glow: [ID3D11PixelShader; 2],
    last: ID3D11PixelShader,
}

pub struct Renderer {
    pub device: ID3D11Device,
    pub context: ID3D11DeviceContext,
    pass: Pass,
    constants: ID3D11Buffer,
    targets: Option<Targets>,
    /// Index in `DETAILS`.
    detail: usize,
    meter: Meter,
    /// It has checked its speed at least once with this detail.
    settled: bool,
    /// Milliseconds the graphics card took per frame, the last time it was measured.
    pub time: f64,
}

macro_rules! shader {
    ($name:literal) => {
        include_bytes!(concat!("../../shaders/Drift", $name, ".cso"))
    };
}

impl Renderer {
    pub fn new() -> Result<Self> {
        let (device, context) = gpu::device()?;
        Self::with(device, context)
    }

    pub fn with(device: ID3D11Device, context: ID3D11DeviceContext) -> Result<Self> {
        let d = &device;
        let pixel = |code: &[u8]| made(|o| unsafe { d.CreatePixelShader(code, None, Some(o)) });
        unsafe {
            let pass = Pass {
                vertex: made(|o| d.CreateVertexShader(shader!("VS"), None, Some(o)))?,
                scene: [pixel(shader!("SceneLightPS"))?, pixel(shader!("ScenePS"))?],
                lens: [pixel(shader!("LensLightPS"))?, pixel(shader!("LensPS"))?],
                glow: [pixel(shader!("BloomXPS"))?, pixel(shader!("BloomYPS"))?],
                last: pixel(shader!("FinalPS"))?,
            };
            let constants = gpu::constants::<Moment>(d)?;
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
    pub fn draw(&mut self, moment: &Moment, output: &ID3D11Texture2D, size: (u32, u32), period: f64) -> Result<()> {
        self.choose_detail(period * 1000.0 * SHARE);
        if self.targets.as_ref().is_none_or(|t| t.size != size) {
            // Free the old ones first, so both never take up memory at once.
            self.targets = None;
            self.targets = Some(Targets::new(&self.device, size, DETAILS[self.detail].divide)?);
        }
        let view = made(|o| unsafe { self.device.CreateRenderTargetView(output, None, Some(o)) })?;
        self.meter.begin(&self.context);
        let t = self.targets.as_ref().unwrap();
        let fine = DETAILS[self.detail].fine as usize;
        let steps = [
            (&self.pass.scene[fine], &t.scene.view, t.scene.size, [None, None]),
            (&self.pass.lens[fine], &t.lens.view, t.lens.size, [Some(&t.scene), None]),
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
            moment.target = [w as f32, h as f32, 0.0, 0.0];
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
        let last = DETAILS.len() - 1;
        let wanted = match time / budget {
            r if r > 5.0 => self.detail + 3,
            r if r > 2.0 => self.detail + 2,
            r if r > 1.0 => self.detail + 1,
            // Each detail costs at most about double the next, so this does not go back and forth.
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
