//! The saved options and starting with Windows. Same file and registry value as 0.2, so
//! updating keeps everything.

use std::{collections::HashMap, fs, path::PathBuf};

use windows::{
    Win32::{Foundation::*, System::Registry::*},
    core::{HSTRING, PCWSTR, w},
};

use crate::{
    APP,
    wave::look::{DRIFT, ENVIRONMENTS, Look},
};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Background {
    #[default]
    Wave,
    Tunnel,
    Drift,
    City,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub background: Background,
    /// Minutes until the background turns into the next one, or 0 to keep it.
    pub turn: u32,
    /// The bars of Deriva tell the hour.
    pub clock: bool,
    /// A card with the load of the processor, the graphics card and the memory.
    pub monitor: bool,
    /// The lights of the computer take the colours of the wallpaper.
    pub lights: bool,
    /// The wave, the moment of the day also for the city, and the frame rate of any background.
    pub look: Look,
    pub all_screens: bool,
    pub auto_pause: bool,
    /// The wallpaper was on when the program was last used.
    pub apply_on_login: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            background: Background::Wave,
            turn: 0,
            clock: false,
            monitor: false,
            lights: false,
            look: Look {
                month: 9,
                environment: 4,
                particles: false,
                fps: 60,
            },
            all_screens: false,
            auto_pause: true,
            apply_on_login: true,
        }
    }
}

fn path() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"AxiLiveWallpaper\settings.json"))
}

impl Settings {
    pub fn load() -> Self {
        path()
            .and_then(|p| fs::read_to_string(p).ok())
            .map_or_else(Self::default, |text| Self::parse(&text))
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = path().ok_or(std::io::ErrorKind::NotFound)?;
        fs::create_dir_all(path.parent().unwrap())?;
        // Written aside and then swapped, so a power cut never leaves half a file.
        let temp = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&temp, self.json())?;
        fs::rename(&temp, &path).inspect_err(|_| {
            let _ = fs::remove_file(&temp);
        })
    }

    fn json(&self) -> String {
        format!(
            r#"{{"month":{},"environment":"{}","fps":{},"particles":{},"allScreens":{},"autoPause":{},"applyOnLogin":{},"background":"{}","clock":{},"monitor":{},"turn":{},"lights":{}}}"#,
            self.look.month,
            ENVIRONMENTS[self.look.environment],
            self.look.fps,
            self.look.particles,
            self.all_screens,
            self.auto_pause,
            self.apply_on_login,
            match self.background {
                Background::Wave => "wave",
                Background::Tunnel => "tunnel",
                Background::Drift => "drift",
                Background::City => "city",
            },
            self.clock,
            self.monitor,
            self.turn,
            self.lights,
        )
    }

    /// Reads the flat object that `json` writes. Whatever is missing or wrong gets its default.
    fn parse(text: &str) -> Self {
        let text = text.trim_start_matches('\u{feff}').trim();
        let fields: HashMap<&str, &str> = text
            .trim_start_matches('{')
            .trim_end_matches('}')
            .split(',')
            .filter_map(|pair| pair.split_once(':'))
            .map(|(key, value)| (key.trim().trim_matches('"'), value.trim()))
            .collect();
        let default = Self::default();
        let flag = |key, default| match fields.get(key) {
            Some(&"true") => true,
            Some(&"false") => false,
            _ => default,
        };
        let number = |key| fields.get(key).and_then(|v| v.parse::<i32>().ok());
        let environment = fields.get("environment").map(|v| v.trim_matches('"'));
        Self {
            background: match fields.get("background") {
                Some(&"\"tunnel\"") => Background::Tunnel,
                Some(&"\"drift\"") => Background::Drift,
                Some(&"\"city\"") => Background::City,
                _ => Background::Wave,
            },
            turn: number("turn").map_or(default.turn, |m| m.clamp(0, 24 * 60) as u32),
            clock: flag("clock", default.clock),
            monitor: flag("monitor", default.monitor),
            lights: flag("lights", default.lights),
            look: Look {
                month: number("month").map_or(default.look.month, |m| m.clamp(1, DRIFT as i32) as u32),
                environment: ENVIRONMENTS
                    .iter()
                    .position(|e| Some(*e) == environment)
                    .unwrap_or(default.look.environment),
                particles: flag("particles", default.look.particles),
                fps: match number("fps") {
                    Some(fps @ (0 | 30)) => fps as u32,
                    _ => default.look.fps,
                },
            },
            all_screens: flag("allScreens", default.all_screens),
            auto_pause: flag("autoPause", default.auto_pause),
            apply_on_login: flag("applyOnLogin", default.apply_on_login),
        }
    }
}

const RUN: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");

fn startup_command() -> String {
    let exe = std::env::current_exe().unwrap_or_default();
    format!("\"{}\" --tray", exe.display())
}

fn startup_value() -> Option<String> {
    let name = HSTRING::from(APP);
    let mut buffer = [0u16; 1024];
    let mut size = size_of_val(&buffer) as u32;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN,
            &name,
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        )
    }
    .ok()
    .ok()?;
    Some(String::from_utf16_lossy(
        &buffer[..(size as usize / 2).saturating_sub(1)],
    ))
}

fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

pub fn starts_with_windows() -> bool {
    startup_value().is_some_and(|v| same(&v, &startup_command()))
}

pub fn set_starts_with_windows(on: bool) -> Result<(), String> {
    let name = HSTRING::from(APP);
    let command = startup_command();
    match startup_value() {
        Some(other) if !same(&other, &command) => {
            return Err("Hay otra entrada AXI Live Wallpaper con una ruta distinta. No se toca.".into());
        }
        current if current.is_some() == on => return Ok(()),
        _ => {}
    }
    let result = unsafe {
        if on {
            let value = crate::wide(&command);
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN,
                &name,
                REG_SZ.0,
                Some(value.as_ptr().cast()),
                size_of_val(&value[..]) as u32,
            )
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, &name)
        }
    };
    if result != ERROR_SUCCESS || starts_with_windows() != on {
        return Err("No se pudo verificar el ajuste de inicio automático.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_it_writes() {
        let settings = Settings {
            background: Background::Drift,
            turn: 30,
            clock: true,
            monitor: true,
            lights: true,
            look: Look {
                month: DRIFT,
                environment: 0,
                particles: true,
                fps: 0,
            },
            all_screens: true,
            auto_pause: false,
            apply_on_login: false,
        };
        for background in [
            Background::Wave,
            Background::Tunnel,
            Background::Drift,
            Background::City,
        ] {
            let settings = Settings { background, ..settings };
            assert_eq!(Settings::parse(&settings.json()), settings);
        }
    }

    #[test]
    fn reads_the_file_of_version_0_2() {
        let text = r#"{"month":12,"environment":"music_1","fps":30,"particles":true,"allScreens":false,"autoPause":true,"applyOnLogin":true}"#;
        let settings = Settings::parse(text);
        assert_eq!(
            settings.look,
            Look {
                month: 12,
                environment: 11,
                particles: true,
                fps: 30
            }
        );
        assert_eq!(settings.background, Background::Wave);
        // What it had stays the same, so an older version can read it too.
        assert!(settings.json().starts_with(text.trim_end_matches('}')));
    }

    #[test]
    fn replaces_wrong_values() {
        assert_eq!(Settings::parse(""), Settings::default());
        assert_eq!(Settings::parse("not json"), Settings::default());
        let odd = Settings::parse(r#"{ "month": -4, "environment": "x", "fps": 7, "particles": 1 }"#);
        assert_eq!(
            odd.look,
            Look {
                month: 1,
                ..Settings::default().look
            }
        );
    }
}
