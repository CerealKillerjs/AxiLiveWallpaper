//! Plays a background in a small window, with or without the lights, and tells what it costs.
//! Usage: player <wave|tunnel|drift|city> <seconds> [lights]
//! It draws 2560x1440 pixels whatever the size of the window.

#[cfg(windows)]
fn main() -> windows::core::Result<()> {
    use std::time::{Duration, Instant};

    use axi::{
        player::{Place, Player},
        settings::{Background, Settings},
    };
    use windows::{
        Win32::{
            Foundation::FILETIME,
            System::Threading::{GetCurrentProcess, GetProcessTimes},
            UI::WindowsAndMessaging::*,
        },
        core::w,
    };

    let args: Vec<String> = std::env::args().collect();
    let settings = Settings {
        background: match args[1].as_str() {
            "tunnel" => Background::Tunnel,
            "drift" => Background::Drift,
            "city" => Background::City,
            _ => Background::Wave,
        },
        lights: args.iter().any(|a| a == "lights"),
        ..Settings::load()
    };
    let settings = Settings { turn: 0, ..settings };
    let seconds: f64 = args[2].parse().unwrap();
    let spent = || unsafe {
        let mut t = [FILETIME::default(); 4];
        let [a, b, kernel, user] = &mut t;
        let _ = GetProcessTimes(GetCurrentProcess(), a, b, kernel, user);
        let ms = |t: &FILETIME| ((t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64) as f64 / 1e4;
        ms(kernel) + ms(user)
    };
    unsafe {
        let style = WS_OVERLAPPED | WS_VISIBLE;
        let ex = WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
        let window = CreateWindowExW(
            ex,
            w!("STATIC"),
            w!("AXI"),
            style,
            40,
            40,
            480,
            300,
            None,
            None,
            None,
            None,
        )?;
        let place = Place {
            size: (2560, 1440),
            corner: (2560, 0),
            dpi: 96,
        };
        let player = Player::new(window, window, 1, settings, place, false)?;
        let mut start = None;
        let began = Instant::now();
        // The first seconds, when everything loads, do not count.
        while began.elapsed().as_secs_f64() < seconds + 3.0 {
            let mut message = MSG::default();
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&message);
            }
            if start.is_none() && began.elapsed().as_secs_f64() > 3.0 {
                start = Some((Instant::now(), spent(), player.frames()));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let (time, cpu, frames) = start.unwrap();
        let time = time.elapsed().as_secs_f64();
        println!(
            "{} lights={}: {:.0} fps, {:.2} % of one core {}",
            args[1],
            settings.lights,
            (player.frames() - frames) as f64 / time,
            (spent() - cpu) / 10.0 / time,
            player.error()
        );
        drop(player);
        let _ = DestroyWindow(window);
    }
    Ok(())
}

#[cfg(not(windows))]
fn main() {}
