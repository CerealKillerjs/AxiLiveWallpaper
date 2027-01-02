//! Keyboards and other devices that offer their lights as a "lamp array", the standard of USB for
//! lights (HID Usage Tables, page 0x59) that Windows calls Dynamic Lighting. They tell where each
//! lamp is, so the picture lands on the keys as it is on the screen.

use windows::{
    Win32::{
        Devices::{DeviceAndDriverInstallation::*, HumanInterfaceDevice::*},
        Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE},
        Storage::FileSystem::*,
    },
    core::PCWSTR,
};

use super::{Rgb, Scene, byte};

const PAGE: u16 = 0x59;
const LAMP_ARRAY: u16 = 0x01;
// The reports, by the usage of their collection.
const ARRAY_ATTRIBUTES: u16 = 0x02;
const LAMP_REQUEST: u16 = 0x20;
const LAMP_RESPONSE: u16 = 0x22;
const MULTI_UPDATE: u16 = 0x50;
const CONTROL: u16 = 0x70;

/// Lamps in each update, and its size with the number of the report.
const BATCH: usize = 8;
const UPDATE_SIZE: usize = 3 + BATCH * 6;
/// Shows the colours that came since the last time.
const COMPLETE: u8 = 1;

/// ASUS boards, which go by OpenRGB.
const ASUS: u16 = 0x0b05;
pub const LOGITECH: u16 = 0x046d;

pub struct Lamps {
    device: Device,
    pub vendor: u16,
    update: u8,
    control: u8,
    /// Where each lamp is, from 0 to 1.
    places: Vec<(f32, f32)>,
    shown: Vec<[u8; 3]>,
}

struct Device {
    handle: HANDLE,
    /// Bytes of every feature report, which all go with the size of the largest.
    size: usize,
}

impl Drop for Device {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.handle) };
    }
}

impl Device {
    fn set(&self, report: &[u8]) -> bool {
        let mut data = report.to_vec();
        data.resize(self.size.max(report.len()), 0);
        unsafe { HidD_SetFeature(self.handle, data.as_ptr().cast(), data.len() as u32) }
    }

    fn get(&self, report: u8) -> Option<Vec<u8>> {
        let mut data = vec![0; self.size];
        data[0] = report;
        unsafe { HidD_GetFeature(self.handle, data.as_mut_ptr().cast(), data.len() as u32) }.then_some(data)
    }
}

/// Every lamp array that lets itself be used.
pub fn open() -> Vec<Lamps> {
    interfaces().iter().filter_map(|path| Lamps::open(path)).collect()
}

fn interfaces() -> Vec<Vec<u16>> {
    unsafe {
        let class = HidD_GetHidGuid();
        let mut length = 0;
        let present = CM_GET_DEVICE_INTERFACE_LIST_PRESENT;
        if CM_Get_Device_Interface_List_SizeW(&mut length, &class, None, present) != CR_SUCCESS {
            return Vec::new();
        }
        let mut list = vec![0u16; length as usize];
        if CM_Get_Device_Interface_ListW(&class, None, &mut list, present) != CR_SUCCESS {
            return Vec::new();
        }
        list.split(|&c| c == 0)
            .filter(|path| !path.is_empty())
            .map(|path| path.iter().copied().chain([0]).collect())
            .collect()
    }
}

impl Lamps {
    fn open(path: &[u16]) -> Option<Self> {
        let connect = |access: u32| unsafe {
            CreateFileW(
                PCWSTR(path.as_ptr()),
                access,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_FLAGS_AND_ATTRIBUTES(0),
                None,
            )
            .map(|handle| Device { handle, size: 0 })
            .ok()
        };
        // First without touching it, because most are not what this looks for.
        let (size, reports) = describe(&connect(0)?)?;
        let report = |usage| reports.iter().find(|r| r.0 == usage).map(|r| r.1);
        let (update, control) = (report(MULTI_UPDATE)?, report(CONTROL)?);
        let (array, ask, answer) = (report(ARRAY_ATTRIBUTES)?, report(LAMP_REQUEST)?, report(LAMP_RESPONSE)?);

        let mut device = connect(GENERIC_READ.0 | GENERIC_WRITE.0)?;
        device.size = size;
        let mut attributes = HIDD_ATTRIBUTES {
            Size: size_of::<HIDD_ATTRIBUTES>() as u32,
            ..Default::default()
        };
        unsafe { HidD_GetAttributes(device.handle, &mut attributes) };
        if attributes.VendorID == ASUS || size < UPDATE_SIZE {
            return None;
        }
        let about = device.get(array)?;
        let count = u16::from_le_bytes([about[1], about[2]]);
        let (width, height) = (number(&about, 3), number(&about, 7));
        let mut places = Vec::with_capacity(count as usize);
        for lamp in 0..count {
            let [low, high] = lamp.to_le_bytes();
            if !device.set(&[ask, low, high]) {
                return None;
            }
            let about = device.get(answer)?;
            places.push((number(&about, 3) / width.max(1.0), number(&about, 7) / height.max(1.0)));
        }
        // Until now it has done its own effects.
        device.set(&[control, 0]).then(|| Self {
            device,
            vendor: attributes.VendorID,
            update,
            control,
            shown: Vec::new(),
            places,
        })
    }

    /// False when the device is gone.
    pub fn show(&mut self, scene: &Scene) -> bool {
        let colors: Vec<[u8; 3]> = self
            .places
            .iter()
            .map(|&(x, y)| bright(scene.at(x, y)).map(byte))
            .collect();
        if colors == self.shown {
            return true;
        }
        let last = colors.len().saturating_sub(1) / BATCH;
        let sent = colors
            .chunks(BATCH)
            .enumerate()
            .all(|(i, some)| self.device.set(&batch(self.update, i * BATCH, some, i == last)));
        self.shown = colors;
        sent
    }
}

impl Drop for Lamps {
    /// The device goes back to its own effects.
    fn drop(&mut self) {
        self.device.set(&[self.control, 1]);
    }
}

/// Keys let little light through, so what is dark on the screen would look off. This raises the
/// dark colours the most and keeps their hue.
fn bright(color: Rgb) -> Rgb {
    let top = color.iter().fold(0.0f32, |a, &b| a.max(b));
    if top <= 0.0 {
        return color;
    }
    let wanted = (top.sqrt() * 1.2).min(1.0);
    color.map(|v| v * wanted / top)
}

/// An update of some lamps that follow one another: how many, flags, their numbers and their
/// colours with intensity.
fn batch(report: u8, first: usize, colors: &[[u8; 3]], last: bool) -> [u8; UPDATE_SIZE] {
    let mut data = [0; UPDATE_SIZE];
    data[..3].copy_from_slice(&[report, colors.len() as u8, if last { COMPLETE } else { 0 }]);
    for (i, &[r, g, b]) in colors.iter().enumerate() {
        let number = 3 + i * 2;
        data[number..number + 2].copy_from_slice(&((first + i) as u16).to_le_bytes());
        let color = 3 + BATCH * 2 + i * 4;
        data[color..color + 4].copy_from_slice(&[r, g, b, 255]);
    }
    data
}

/// A length in micrometres.
fn number(report: &[u8], at: usize) -> f32 {
    u32::from_le_bytes(report[at..at + 4].try_into().unwrap()) as f32
}

/// The size of the feature reports of a lamp array, and the number of each one by its usage.
fn describe(device: &Device) -> Option<(usize, Vec<(u16, u8)>)> {
    unsafe {
        let mut about = PHIDP_PREPARSED_DATA::default();
        if !HidD_GetPreparsedData(device.handle, &mut about) {
            return None;
        }
        let mut caps = HIDP_CAPS::default();
        let mut reports = Vec::new();
        if HidP_GetCaps(about, &mut caps) == HIDP_STATUS_SUCCESS && (caps.UsagePage, caps.Usage) == (PAGE, LAMP_ARRAY) {
            let mut count = caps.NumberFeatureValueCaps;
            let mut values = vec![HIDP_VALUE_CAPS::default(); count as usize];
            if HidP_GetValueCaps(HidP_Feature, values.as_mut_ptr(), &mut count, about) == HIDP_STATUS_SUCCESS {
                reports.extend(values[..count as usize].iter().map(|v| (v.LinkUsage, v.ReportID)));
            }
            let mut count = caps.NumberFeatureButtonCaps;
            let mut buttons = vec![HIDP_BUTTON_CAPS::default(); count as usize];
            if count > 0
                && HidP_GetButtonCaps(HidP_Feature, buttons.as_mut_ptr(), &mut count, about) == HIDP_STATUS_SUCCESS
            {
                reports.extend(buttons[..count as usize].iter().map(|b| (b.LinkUsage, b.ReportID)));
            }
        }
        HidD_FreePreparsedData(about);
        (!reports.is_empty()).then_some((caps.FeatureReportByteLength as usize, reports))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_brighter_and_keep_their_hue() {
        assert_eq!(bright([0.0; 3]), [0.0; 3]);
        assert_eq!(bright([1.0, 0.5, 0.0]), [1.0, 0.5, 0.0]);
        let c = bright([0.01, 0.16, 0.25]);
        assert!((c[2] - 0.6).abs() < 1e-5 && (c[1] / c[2] - 0.64).abs() < 1e-5);
        assert!(bright([0.0001, 0.0, 0.0])[0] < 0.02);
    }

    #[test]
    fn updates_say_which_lamps_and_when_to_show_them() {
        let data = batch(4, 8, &[[1, 2, 3], [4, 5, 6]], true);
        assert_eq!(data.len(), 51);
        assert_eq!(data[..7], [4, 2, COMPLETE, 8, 0, 9, 0]);
        assert_eq!(data[19..27], [1, 2, 3, 255, 4, 5, 6, 255]);
        assert_eq!(batch(4, 0, &[[0; 3]], false)[2], 0);
    }

    /// `cargo test --lib lamps -- --ignored --nocapture` lights them for some seconds.
    #[test]
    #[ignore = "changes the lights of this computer"]
    fn this_computer_lights_up() {
        let started = std::time::Instant::now();
        let mut all = open();
        println!("found in {:?}", started.elapsed());
        for lamps in &mut all {
            let end = lamps
                .places
                .iter()
                .fold((0.0f32, 0.0f32), |a, p| (a.0.max(p.0), a.1.max(p.1)));
            println!(
                "vendor {:04x}, {} lamps, up to {end:?}",
                lamps.vendor,
                lamps.places.len()
            );
            let (mut steps, mut spent) = (0, std::time::Duration::ZERO);
            let started = std::time::Instant::now();
            while started.elapsed().as_secs() < 8 {
                let t = started.elapsed().as_secs_f32();
                let pixels = (0..40).map(|x| {
                    if (x as f32 / 40.0 - t / 3.0).rem_euclid(1.0) < 0.3 {
                        [0.0, 1.0, 0.9]
                    } else {
                        [0.5, 0.0, 0.6]
                    }
                });
                let scene = Scene {
                    frame: super::super::Frame {
                        size: (40, 1),
                        pixels: pixels.collect(),
                    },
                    turn: 0.0,
                };
                let began = std::time::Instant::now();
                assert!(lamps.show(&scene));
                spent += began.elapsed();
                steps += 1;
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            println!("{steps} steps, {:?} each", spent / steps);
        }
    }
}
