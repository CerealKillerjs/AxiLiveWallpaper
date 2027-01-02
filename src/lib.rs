//! AXI Live Wallpaper: animated backgrounds behind the desktop icons.
#![cfg(windows)]

pub mod city;
pub mod cycle;
pub mod desktop;
pub mod drift;
pub mod film;
pub mod gpu;
pub mod lights;
pub mod monitor;
pub mod panel;
pub mod player;
pub mod settings;
pub mod tunnel;
pub mod wallpaper;
pub mod wave;

use windows::{
    Win32::{Foundation::HINSTANCE, System::LibraryLoader::GetModuleHandleW},
    core::PCWSTR,
};

pub const APP: &str = "AXI Live Wallpaper";

pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// Calls `f` with a null-terminated copy of `text`.
pub fn with_wide<T>(text: &str, f: impl FnOnce(PCWSTR) -> T) -> T {
    let text = wide(text);
    f(PCWSTR(text.as_ptr()))
}

pub fn instance() -> HINSTANCE {
    unsafe { GetModuleHandleW(None) }.unwrap_or_default().into()
}
