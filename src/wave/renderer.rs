//! Draws the wave with Direct3D 11.

use std::ffi::c_void;

use windows::{
    Win32::{
        Foundation::HMODULE,
        Graphics::{
            Direct3D::*,
            Direct3D11::*,
            Dxgi::{Common::*, IDXGIDevice1},
        },
    },
    core::{Interface, Result},
};

use super::{
    look::{SPARKS, Shade, sparks},
    spline::{HEIGHT, Spline, WIDTH},
};

pub const FORMAT: DXGI_FORMAT = DXGI_FORMAT_B8G8R8A8_UNORM;

/// The browser smooths the edges of the ribbon with four samples per pixel.
const SAMPLES: DXGI_SAMPLE_DESC = DXGI_SAMPLE_DESC { Count: 4, Quality: 0 };

const GRID: usize = 100;
const GRID_INDICES: usize = (GRID - 1) * (GRID - 1) * 6;

/// One moment of the animation.
pub struct Scene {
    pub shade: Shade,
    pub time: f64,
    pub fade: f64,
    pub reveal: f64,
    pub particles: bool,
    /// 1 at 96 dpi.
    pub scale: f32,
}

/// Same layout as `cbuffer Frame` in wave.hlsl.
#[repr(C)]
#[derive(Clone, Copy)]
struct Frame {
    phase: [f32; 4],
    ripple2: f32,
    scroll: f32,
    reveal: f32,
    fade: f32,
    start: [f32; 3],
    dir_x: f32,
    end: [f32; 3],
    dir_y: f32,
    t_min: f32,
    t_span: f32,
    ribbon_alpha: f32,
    fresnel_scale: f32,
    pixel: [f32; 2],
    spark_time: f32,
    point_scale: f32,
}

impl Frame {
    fn new(scene: &Scene, size: (u32, u32)) -> Self {
        let s = &scene.shade;
        // The ribbon moves a little slower than the dust.
        let t = scene.time * 0.7;
        let wrap = |speed: f64| (t * speed).rem_euclid(std::f64::consts::TAU) as f32;
        Self {
            phase: [wrap(0.18), wrap(0.5), wrap(0.18 * 0.25), wrap(0.18 * 0.7)],
            ripple2: wrap(0.18 * 0.35),
            scroll: (t * 0.18 * 0.04).fract() as f32,
            reveal: scene.reveal as f32,
            fade: scene.fade as f32,
            start: s.start.map(|v| v as f32),
            dir_x: s.dir[0] as f32,
            end: s.end.map(|v| v as f32),
            dir_y: s.dir[1] as f32,
            t_min: s.t_min as f32,
            t_span: s.t_span as f32,
            ribbon_alpha: (0.7 * s.brightness) as f32,
            fresnel_scale: s.fresnel_scale as f32,
            pixel: [2.0 / size.0 as f32, 2.0 / size.1 as f32],
            spark_time: (scene.time + 180.0) as f32,
            point_scale: scene.scale.clamp(1.0, 2.0),
        }
    }
}

struct Target {
    size: (u32, u32),
    texture: ID3D11Texture2D,
    view: ID3D11RenderTargetView,
}

pub struct Renderer {
    pub device: ID3D11Device,
    pub context: ID3D11DeviceContext,
    target: Option<Target>,
    heights: ID3D11Texture2D,
    field: Box<[f32; WIDTH * HEIGHT]>,
    constants: ID3D11Buffer,
    grid: ID3D11Buffer,
    sparks: ID3D11Buffer,
    plate_vs: ID3D11VertexShader,
    plate_ps: ID3D11PixelShader,
    ribbon_vs: ID3D11VertexShader,
    ribbon_ps: ID3D11PixelShader,
    ribbon_layout: ID3D11InputLayout,
    spark_vs: ID3D11VertexShader,
    spark_ps: ID3D11PixelShader,
    spark_layout: ID3D11InputLayout,
    over: ID3D11BlendState,
    add: ID3D11BlendState,
}

macro_rules! shader {
    ($name:literal) => {
        include_bytes!(concat!("../../shaders/", $name, ".cso"))
    };
}

/// The out parameter of a Direct3D call that succeeded.
fn made<T>(call: impl FnOnce(&mut Option<T>) -> Result<()>) -> Result<T> {
    let mut out = None;
    call(&mut out)?;
    out.ok_or_else(|| windows::Win32::Foundation::E_POINTER.into())
}

impl Renderer {
    pub fn new() -> Result<Self> {
        // The software renderer is the last resort, for computers without a usable graphics driver.
        let (device, context) =
            create_device(D3D_DRIVER_TYPE_HARDWARE).or_else(|_| create_device(D3D_DRIVER_TYPE_WARP))?;
        // Waiting frames only add delay.
        unsafe { device.cast::<IDXGIDevice1>()?.SetMaximumFrameLatency(1)? };

        let d = &device;
        let (vertices, indices) = grid();
        unsafe {
            let ribbon_code = shader!("RibbonVS");
            let spark_code = shader!("SparkVS");
            let grid = buffer(d, &vertices, D3D11_BIND_VERTEX_BUFFER)?;
            let grid_indices = buffer(d, &indices, D3D11_BIND_INDEX_BUFFER)?;
            let heights = made(|o| {
                d.CreateTexture2D(
                    &D3D11_TEXTURE2D_DESC {
                        Width: WIDTH as u32,
                        Height: HEIGHT as u32,
                        MipLevels: 1,
                        ArraySize: 1,
                        Format: DXGI_FORMAT_R32_FLOAT,
                        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                        Usage: D3D11_USAGE_DYNAMIC,
                        BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                        CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                        MiscFlags: 0,
                    },
                    None,
                    Some(o),
                )
            })?;
            let heights_view = made(|o| d.CreateShaderResourceView(&heights, None, Some(o)))?;
            let constants = made(|o| {
                d.CreateBuffer(
                    &D3D11_BUFFER_DESC {
                        ByteWidth: size_of::<Frame>() as u32,
                        Usage: D3D11_USAGE_DYNAMIC,
                        BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                        CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                        ..Default::default()
                    },
                    None,
                    Some(o),
                )
            })?;
            let sampler = made(|o| {
                d.CreateSamplerState(
                    &D3D11_SAMPLER_DESC {
                        Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                        AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                        AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                        AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                        ComparisonFunc: D3D11_COMPARISON_NEVER,
                        MaxLOD: f32::MAX,
                        ..Default::default()
                    },
                    Some(o),
                )
            })?;
            let raster = made(|o| {
                d.CreateRasterizerState(
                    &D3D11_RASTERIZER_DESC {
                        FillMode: D3D11_FILL_SOLID,
                        CullMode: D3D11_CULL_NONE,
                        DepthClipEnable: true.into(),
                        MultisampleEnable: true.into(),
                        ..Default::default()
                    },
                    Some(o),
                )
            })?;

            // Everything that is the same in every draw is bound once.
            context.IASetIndexBuffer(&grid_indices, DXGI_FORMAT_R16_UINT, 0);
            context.VSSetConstantBuffers(0, Some(&[Some(constants.clone())]));
            context.PSSetConstantBuffers(0, Some(&[Some(constants.clone())]));
            context.VSSetShaderResources(0, Some(&[Some(heights_view)]));
            context.VSSetSamplers(0, Some(&[Some(sampler)]));
            context.RSSetState(&raster);

            Ok(Self {
                plate_vs: made(|o| d.CreateVertexShader(shader!("PlateVS"), None, Some(o)))?,
                plate_ps: made(|o| d.CreatePixelShader(shader!("PlatePS"), None, Some(o)))?,
                ribbon_vs: made(|o| d.CreateVertexShader(ribbon_code, None, Some(o)))?,
                ribbon_ps: made(|o| d.CreatePixelShader(shader!("RibbonPS"), None, Some(o)))?,
                ribbon_layout: layout(d, ribbon_code, DXGI_FORMAT_R32G32_FLOAT, false)?,
                spark_vs: made(|o| d.CreateVertexShader(spark_code, None, Some(o)))?,
                spark_ps: made(|o| d.CreatePixelShader(shader!("SparkPS"), None, Some(o)))?,
                spark_layout: layout(d, spark_code, DXGI_FORMAT_R32G32B32_FLOAT, true)?,
                over: blend(d, D3D11_BLEND_SRC_ALPHA, D3D11_BLEND_INV_SRC_ALPHA)?,
                add: blend(d, D3D11_BLEND_ONE, D3D11_BLEND_ONE)?,
                sparks: buffer(d, &sparks(), D3D11_BIND_VERTEX_BUFFER)?,
                target: None,
                field: vec![0.0; WIDTH * HEIGHT].try_into().unwrap(),
                grid,
                heights,
                constants,
                device,
                context,
            })
        }
    }

    /// Draws one frame into `output`, a texture of `size` pixels in `FORMAT`.
    pub fn draw(
        &mut self,
        scene: &Scene,
        spline: &mut Spline,
        output: &ID3D11Texture2D,
        size: (u32, u32),
    ) -> Result<()> {
        spline.write(scene.time * 0.7, &mut self.field);
        self.resize(size)?;
        let c = &self.context;
        let target = self.target.as_ref().unwrap();
        unsafe {
            write_rows(c, (&self.heights).into(), &self.field[..], WIDTH)?;
            write_rows(c, (&self.constants).into(), &[Frame::new(scene, size)], 1)?;

            c.OMSetRenderTargets(Some(&[Some(target.view.clone())]), None);
            c.RSSetViewports(Some(&[D3D11_VIEWPORT {
                Width: size.0 as f32,
                Height: size.1 as f32,
                MaxDepth: 1.0,
                ..Default::default()
            }]));

            c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            c.IASetInputLayout(None);
            c.VSSetShader(&self.plate_vs, None);
            c.PSSetShader(&self.plate_ps, None);
            c.OMSetBlendState(None, None, u32::MAX);
            c.Draw(3, 0);

            if scene.reveal > 0.0 {
                c.IASetInputLayout(&self.ribbon_layout);
                c.VSSetShader(&self.ribbon_vs, None);
                c.PSSetShader(&self.ribbon_ps, None);
                c.OMSetBlendState(&self.over, None, u32::MAX);
                bind_vertices(c, &self.grid, size_of::<[f32; 2]>());
                c.DrawIndexed(GRID_INDICES as u32, 0, 0);

                if scene.particles {
                    c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
                    c.IASetInputLayout(&self.spark_layout);
                    c.VSSetShader(&self.spark_vs, None);
                    c.PSSetShader(&self.spark_ps, None);
                    c.OMSetBlendState(&self.add, None, u32::MAX);
                    bind_vertices(c, &self.sparks, size_of::<[f32; 3]>());
                    c.DrawInstanced(4, SPARKS as u32, 0, 0);
                }
            }
            c.ResolveSubresource(output, 0, &target.texture, 0, FORMAT);
        }
        Ok(())
    }

    fn resize(&mut self, size: (u32, u32)) -> Result<()> {
        if self.target.as_ref().is_some_and(|t| t.size == size) {
            return Ok(());
        }
        // Free the old one first, so both never take up memory at once.
        self.target = None;
        unsafe {
            self.context.OMSetRenderTargets(None, None);
            let texture = made(|o| {
                self.device.CreateTexture2D(
                    &D3D11_TEXTURE2D_DESC {
                        Width: size.0,
                        Height: size.1,
                        MipLevels: 1,
                        ArraySize: 1,
                        Format: FORMAT,
                        SampleDesc: SAMPLES,
                        Usage: D3D11_USAGE_DEFAULT,
                        BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32,
                        CPUAccessFlags: 0,
                        MiscFlags: 0,
                    },
                    None,
                    Some(o),
                )
            })?;
            let view = made(|o| self.device.CreateRenderTargetView(&texture, None, Some(o)))?;
            self.target = Some(Target { size, texture, view });
        }
        Ok(())
    }
}

fn create_device(kind: D3D_DRIVER_TYPE) -> Result<(ID3D11Device, ID3D11DeviceContext)> {
    let (mut device, mut context) = (None, None);
    // Only one thread uses the device, and this drawing is too light for driver worker threads.
    let base = D3D11_CREATE_DEVICE_SINGLETHREADED | D3D11_CREATE_DEVICE_BGRA_SUPPORT;
    let quiet = base | D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS;
    let mut create = |flags| unsafe {
        D3D11CreateDevice(
            None,
            kind,
            HMODULE::default(),
            flags,
            Some(&[D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_10_1, D3D_FEATURE_LEVEL_10_0]),
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            Some(&mut context),
        )
    };
    create(quiet).or_else(|_| create(base))?;
    match (device, context) {
        (Some(device), Some(context)) => Ok((device, context)),
        _ => Err(windows::Win32::Foundation::E_POINTER.into()),
    }
}

/// A flat sheet over the whole screen. The triangles keep the order of the original strips,
/// because the ribbon is translucent and folds over itself.
fn grid() -> (Vec<[f32; 2]>, Vec<u16>) {
    let at = |i: usize| i as f32 / (GRID - 1) as f32 * 2.0 - 1.0;
    let vertices = (0..GRID * GRID).map(|i| [at(i % GRID), at(i / GRID)]).collect();
    let mut indices = Vec::with_capacity(GRID_INDICES);
    for y in 0..GRID - 1 {
        for x in 0..GRID - 1 {
            let low = (y * GRID + x) as u16;
            let high = low + GRID as u16;
            indices.extend([high, low, high + 1, low, high + 1, low + 1]);
        }
    }
    (vertices, indices)
}

unsafe fn buffer<T>(device: &ID3D11Device, data: &[T], bind: D3D11_BIND_FLAG) -> Result<ID3D11Buffer> {
    made(|o| unsafe {
        device.CreateBuffer(
            &D3D11_BUFFER_DESC {
                ByteWidth: size_of_val(data) as u32,
                Usage: D3D11_USAGE_IMMUTABLE,
                BindFlags: bind.0 as u32,
                ..Default::default()
            },
            Some(&D3D11_SUBRESOURCE_DATA {
                pSysMem: data.as_ptr().cast::<c_void>(),
                ..Default::default()
            }),
            Some(o),
        )
    })
}

unsafe fn layout(
    device: &ID3D11Device,
    code: &[u8],
    format: DXGI_FORMAT,
    per_instance: bool,
) -> Result<ID3D11InputLayout> {
    let element = D3D11_INPUT_ELEMENT_DESC {
        SemanticName: windows::core::s!("POSITION"),
        Format: format,
        InputSlotClass: if per_instance {
            D3D11_INPUT_PER_INSTANCE_DATA
        } else {
            D3D11_INPUT_PER_VERTEX_DATA
        },
        InstanceDataStepRate: per_instance as u32,
        ..Default::default()
    };
    made(|o| unsafe { device.CreateInputLayout(&[element], code, Some(o)) })
}

unsafe fn blend(device: &ID3D11Device, src: D3D11_BLEND, dest: D3D11_BLEND) -> Result<ID3D11BlendState> {
    let mut desc = D3D11_BLEND_DESC::default();
    desc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
        BlendEnable: true.into(),
        SrcBlend: src,
        DestBlend: dest,
        BlendOp: D3D11_BLEND_OP_ADD,
        SrcBlendAlpha: D3D11_BLEND_ZERO,
        DestBlendAlpha: D3D11_BLEND_ONE,
        BlendOpAlpha: D3D11_BLEND_OP_ADD,
        RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
    };
    made(|o| unsafe { device.CreateBlendState(&desc, Some(o)) })
}

unsafe fn bind_vertices(context: &ID3D11DeviceContext, buffer: &ID3D11Buffer, stride: usize) {
    unsafe { context.IASetVertexBuffers(0, 1, Some(&Some(buffer.clone())), Some(&(stride as u32)), Some(&0)) }
}

/// Replaces the contents of a dynamic resource, `row` elements at a time.
unsafe fn write_rows<T: Copy>(
    context: &ID3D11DeviceContext,
    resource: &ID3D11Resource,
    data: &[T],
    row: usize,
) -> Result<()> {
    let mut map = D3D11_MAPPED_SUBRESOURCE::default();
    unsafe {
        context.Map(resource, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut map))?;
        for (i, from) in data.chunks_exact(row).enumerate() {
            let to = map.pData.byte_add(i * map.RowPitch as usize).cast::<T>();
            to.copy_from_nonoverlapping(from.as_ptr(), row);
        }
        context.Unmap(resource, 0);
    }
    Ok(())
}
