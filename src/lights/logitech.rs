//! Keyboards and mice of Logitech, through the LED SDK that G HUB installs. G HUB keeps the
//! control: it decides whether programs may change the lights, and gets them back at the end.

use std::{ffi::c_void, time::Duration};

use windows::{
    Win32::{
        Foundation::{FreeLibrary, HMODULE},
        System::{LibraryLoader::*, Registry::*},
    },
    core::{PCSTR, PCWSTR, s, w},
};

use super::{Scene, byte};

/// Where the SDK says that its library is registered.
const LIBRARY: PCWSTR = w!(r"SOFTWARE\Classes\CLSID\{a6519e67-7632-4375-afdf-caa889744403}\ServerBinary");
/// The SDK sees every keyboard as this many keys, four bytes each: blue, green, red and alpha.
const KEYS: (usize, usize) = (21, 6);
/// Kinds of device.
const ONE_COLOR: i32 = 2;
const PER_KEY: i32 = 4;

type Init = unsafe extern "C" fn() -> bool;
type SetTarget = unsafe extern "C" fn(i32) -> bool;
type SetAll = unsafe extern "C" fn(i32, i32, i32) -> bool;
type SetKeys = unsafe extern "C" fn(*const u8) -> bool;
type Shutdown = unsafe extern "C" fn();

pub struct Keys {
    library: HMODULE,
    target: SetTarget,
    all: SetAll,
    keys: SetKeys,
    shutdown: Shutdown,
    shown: Vec<u8>,
}

impl Keys {
    pub fn open() -> Option<Self> {
        let mut path = [0u16; 1024];
        let mut size = size_of_val(&path) as u32;
        unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                LIBRARY,
                None,
                RRF_RT_REG_SZ,
                None,
                Some(path.as_mut_ptr().cast()),
                Some(&mut size),
            )
            .ok()
            .ok()?;
            let library = LoadLibraryW(PCWSTR(path.as_ptr())).ok()?;
            let Some((init, keys)) = Self::functions(library) else {
                let _ = FreeLibrary(library);
                return None;
            };
            if !init() {
                // G HUB is not running.
                drop(keys);
                return None;
            }
            // The SDK connects in the background, and forgets what it is told before that.
            std::thread::sleep(Duration::from_millis(500));
            save(library);
            Some(keys)
        }
    }

    unsafe fn functions(library: HMODULE) -> Option<(Init, Self)> {
        unsafe {
            Some((
                function(library, s!("LogiLedInit"))?,
                Self {
                    library,
                    target: function(library, s!("LogiLedSetTargetDevice"))?,
                    all: function(library, s!("LogiLedSetLighting"))?,
                    keys: function(library, s!("LogiLedSetLightingFromBitmap"))?,
                    shutdown: function(library, s!("LogiLedShutdown"))?,
                    shown: Vec::new(),
                },
            ))
        }
    }

    /// False when G HUB is gone.
    pub fn show(&mut self, scene: &Scene) -> bool {
        let mut colors = Vec::with_capacity(KEYS.0 * KEYS.1 * 4);
        for y in 0..KEYS.1 {
            for x in 0..KEYS.0 {
                let at = |i: usize, n: usize| (i as f32 + 0.5) / n as f32;
                let [r, g, b] = scene.at(at(x, KEYS.0), at(y, KEYS.1)).map(byte);
                colors.extend([b, g, r, 255]);
            }
        }
        if colors == self.shown {
            return true;
        }
        let [r, g, b] = scene.whole().map(|v| (v * 100.0).round() as i32);
        let sent = unsafe {
            (self.target)(ONE_COLOR) && (self.all)(r, g, b) && (self.target)(PER_KEY) && (self.keys)(colors.as_ptr())
        };
        self.shown = colors;
        sent
    }
}

impl Drop for Keys {
    fn drop(&mut self) {
        unsafe {
            (self.shutdown)();
            let _ = FreeLibrary(self.library);
        }
    }
}

fn save(library: HMODULE) {
    if let Some(save) = unsafe { function::<Init>(library, s!("LogiLedSaveCurrentLighting")) } {
        unsafe { save() };
    }
}

/// # Safety
/// `T` must be the type of that function.
unsafe fn function<T: Copy>(library: HMODULE, name: PCSTR) -> Option<T> {
    const { assert!(size_of::<T>() == size_of::<*const c_void>()) };
    unsafe { GetProcAddress(library, name).map(|f| std::mem::transmute_copy(&f)) }
}
