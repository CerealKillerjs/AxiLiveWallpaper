//! What the backgrounds share to draw with Direct3D 11.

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

/// The format of the window and of everything drawn into it.
pub const FORMAT: DXGI_FORMAT = DXGI_FORMAT_B8G8R8A8_UNORM;

/// The out parameter of a Direct3D call that succeeded.
pub fn made<T>(call: impl FnOnce(&mut Option<T>) -> Result<()>) -> Result<T> {
    let mut out = None;
    call(&mut out)?;
    out.ok_or_else(|| windows::Win32::Foundation::E_POINTER.into())
}

pub fn device() -> Result<(ID3D11Device, ID3D11DeviceContext)> {
    // The software renderer is the last resort, for computers without a usable graphics driver.
    let (device, context) = create_device(D3D_DRIVER_TYPE_HARDWARE).or_else(|_| create_device(D3D_DRIVER_TYPE_WARP))?;
    // Waiting frames only add delay.
    unsafe { device.cast::<IDXGIDevice1>()?.SetMaximumFrameLatency(1)? };
    Ok((device, context))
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

/// A texture of `size` pixels to draw into and then read.
pub struct Picture {
    pub size: (u32, u32),
    pub texture: ID3D11Texture2D,
    pub read: ID3D11ShaderResourceView,
}

pub fn picture(device: &ID3D11Device, size: (u32, u32)) -> Result<Picture> {
    let desc = D3D11_TEXTURE2D_DESC {
        Width: size.0,
        Height: size.1,
        MipLevels: 1,
        ArraySize: 1,
        Format: FORMAT,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        BindFlags: (D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE).0 as u32,
        ..Default::default()
    };
    unsafe {
        let texture = made(|o| device.CreateTexture2D(&desc, None, Some(o)))?;
        Ok(Picture {
            size,
            read: made(|o| device.CreateShaderResourceView(&texture, None, Some(o)))?,
            texture,
        })
    }
}

/// A table of numbers that the shaders read, rewritten whenever it changes.
pub fn table(
    device: &ID3D11Device,
    size: (usize, usize),
    format: DXGI_FORMAT,
) -> Result<(ID3D11Texture2D, ID3D11ShaderResourceView)> {
    let desc = D3D11_TEXTURE2D_DESC {
        Width: size.0 as u32,
        Height: size.1 as u32,
        MipLevels: 1,
        ArraySize: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_DYNAMIC,
        BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
        CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
        MiscFlags: 0,
    };
    unsafe {
        let texture = made(|o| device.CreateTexture2D(&desc, None, Some(o)))?;
        let read = made(|o| device.CreateShaderResourceView(&texture, None, Some(o)))?;
        Ok((texture, read))
    }
}

/// A buffer for the values that change in every frame.
pub fn constants<T>(device: &ID3D11Device) -> Result<ID3D11Buffer> {
    made(|o| unsafe {
        device.CreateBuffer(
            &D3D11_BUFFER_DESC {
                ByteWidth: size_of::<T>() as u32,
                Usage: D3D11_USAGE_DYNAMIC,
                BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                ..Default::default()
            },
            None,
            Some(o),
        )
    })
}

pub fn linear_sampler(device: &ID3D11Device) -> Result<ID3D11SamplerState> {
    made(|o| unsafe {
        device.CreateSamplerState(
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
    })
}

/// Replaces the contents of a dynamic resource, `row` elements at a time.
///
/// # Safety
/// The resource must be dynamic and have room for `data`.
pub unsafe fn write_rows<T: Copy>(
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
