//! Sends moving colours to the lights of this computer, without any background, to try them.
//! `cargo run --release --example lights -- 20` does it for 20 seconds.

#[cfg(windows)]
fn main() {
    use std::time::{Duration, Instant};

    use axi::lights::{Frame, Lights, aura};

    if std::env::args().any(|a| a == aura::ARGUMENT) {
        let _ = aura::keep();
        return;
    }

    let seconds = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(20.0);
    // `nohold` leaves Armoury Crate writing too, to see the difference.
    aura::hold(!std::env::args().any(|a| a == "nohold"));
    let lights = Lights::start();
    let started = Instant::now();
    let (w, h) = (40, 22);
    while started.elapsed().as_secs_f32() < seconds {
        let t = started.elapsed().as_secs_f32();
        let pixels = (0..w * h)
            .map(|i| {
                // A band of petrol blue that crosses a violet screen every four seconds.
                let x = (i % w) as f32 / w as f32;
                let k = (1.0 - ((x - t / 4.0).rem_euclid(1.0) - 0.5).abs() * 5.0).max(0.0);
                [0.35 - 0.3 * k, 0.05 + 0.55 * k, 0.5 + 0.2 * k]
            })
            .collect();
        lights.show(Frame { size: (w, h), pixels });
        std::thread::sleep(Duration::from_millis(50));
    }
    let ending = Instant::now();
    drop(lights);
    aura::hold(false);
    println!("given back in {:?}", ending.elapsed());
}

#[cfg(not(windows))]
fn main() {}
