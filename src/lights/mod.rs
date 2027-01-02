//! Takes the colours of the background to the lights of the computer.
//!
//! The player hands over a tiny copy of what is on screen, and a thread of its own turns it into
//! colours and sends them, so a slow device never holds a frame. Nothing here talks to hardware
//! directly: keyboards and mice go through the SDK of Logitech G HUB, and the rest through an
//! OpenRGB server that is already running on this computer.

pub mod aura;
pub mod eye;
mod lamps;
mod logitech;
mod openrgb;

use std::{
    sync::mpsc::{Receiver, Sender, channel},
    thread::JoinHandle,
    time::{Duration, Instant},
};

type Rgb = [f32; 3];

/// A tiny copy of the screen, in rows from the top, each colour from 0 to 1.
#[derive(Clone, Debug, Default)]
pub struct Frame {
    pub size: (usize, usize),
    pub pixels: Vec<Rgb>,
}

/// Seconds between attempts to find the programs that control the lights.
const RETRY: Duration = Duration::from_secs(15);
/// How much of the way to the new colours goes in each step, so nothing flickers.
const EASE: f32 = 0.35;
/// Lights that go once around the edge of the screen, and seconds that the colours take to do it.
const LOOP: f32 = 60.0;
const LOOP_SECONDS: f32 = 24.0;

pub struct Lights {
    frames: Option<Sender<Frame>>,
    thread: Option<JoinHandle<()>>,
}

impl Lights {
    pub fn start() -> Self {
        let (frames, incoming) = channel();
        // Without the thread the lights stay as they are, and the wallpaper goes on.
        let thread = std::thread::Builder::new()
            .name("lights".into())
            .spawn(move || run(&incoming))
            .ok();
        Self {
            frames: Some(frames),
            thread,
        }
    }

    pub fn show(&self, frame: Frame) {
        if let Some(frames) = &self.frames {
            let _ = frames.send(frame);
        }
    }
}

impl Drop for Lights {
    /// Waits until every device has its own lights back.
    fn drop(&mut self) {
        self.frames = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn run(frames: &Receiver<Frame>) {
    let started = Instant::now();
    let mut tried: Option<Instant> = None;
    let (mut keys, mut server) = (None, None);
    let mut lamps = Vec::new();
    let mut scene = Scene::default();
    // Without frames, as when a game covers the desktop, the lights keep the last colours.
    while let Ok(mut frame) = frames.recv() {
        if let Some(last) = frames.try_iter().last() {
            frame = last;
        }
        let missing = lamps.is_empty() || server.is_none();
        if missing && tried.is_none_or(|t| t.elapsed() > RETRY) {
            if lamps.is_empty() {
                lamps = lamps::open();
            }
            // The SDK would fight for the same lamps.
            if lamps.iter().any(|l| l.vendor == lamps::LOGITECH) {
                keys = None;
            } else {
                keys = keys.or_else(logitech::Keys::open);
            }
            server = server.or_else(openrgb::Server::open);
            tried = Some(Instant::now());
        }
        scene.look(&frame);
        scene.turn = started.elapsed().as_secs_f32() / LOOP_SECONDS;
        // If one goes away, all are looked for again.
        if !lamps.iter_mut().all(|l| l.show(&scene)) {
            lamps.clear();
        }
        if keys.as_mut().is_some_and(|k| !k.show(&scene)) {
            keys = None;
        }
        if server.as_mut().is_some_and(|s| s.show(&scene).is_err()) {
            server = None;
        }
    }
}

/// The colours that the lights take, already suited to them.
#[derive(Default)]
struct Scene {
    frame: Frame,
    /// Turns that the colours have given around the strips.
    turn: f32,
}

impl Scene {
    fn look(&mut self, seen: &Frame) {
        let gain = gain(seen);
        let new = seen.pixels.iter().map(|&c| vivid(c, gain));
        if self.frame.size != seen.size {
            self.frame = Frame {
                size: seen.size,
                pixels: new.collect(),
            };
            return;
        }
        for (now, new) in self.frame.pixels.iter_mut().zip(new) {
            for i in 0..3 {
                now[i] += (new[i] - now[i]) * EASE;
            }
        }
    }

    /// The colour at a point of the screen, both from 0 to 1.
    fn at(&self, x: f32, y: f32) -> Rgb {
        let (w, h) = self.frame.size;
        if w == 0 || h == 0 {
            return [0.0; 3];
        }
        let place = |v: f32, n: usize| {
            let v = (v.clamp(0.0, 1.0) * n as f32 - 0.5).clamp(0.0, (n - 1) as f32);
            (v as usize, (v as usize + 1).min(n - 1), v.fract())
        };
        let ((x0, x1, fx), (y0, y1, fy)) = (place(x, w), place(y, h));
        let p = |x: usize, y: usize| self.frame.pixels[y * w + x];
        let (a, b, c, d) = (p(x0, y0), p(x1, y0), p(x0, y1), p(x1, y1));
        std::array::from_fn(|i| {
            let (top, bottom) = (a[i] + (b[i] - a[i]) * fx, c[i] + (d[i] - c[i]) * fx);
            top + (bottom - top) * fy
        })
    }

    /// The colour of the light `i` of a strip, which goes around the edge of the screen.
    fn strip(&self, i: usize) -> Rgb {
        let (x, y) = edge(i as f32 / LOOP + self.turn);
        self.at(x, y)
    }

    /// One colour for a whole device.
    fn whole(&self) -> Rgb {
        let n = self.frame.pixels.len().max(1) as f32;
        std::array::from_fn(|i| self.frame.pixels.iter().map(|c| c[i]).sum::<f32>() / n)
    }
}

/// A point near the edge of the screen. Each whole number is one turn.
fn edge(turn: f32) -> (f32, f32) {
    let side = turn.rem_euclid(1.0) * 4.0;
    let along = 0.1 + side.fract() * 0.8;
    match side as u32 {
        0 => (along, 0.1),
        1 => (0.9, along),
        2 => (1.0 - along, 0.9),
        _ => (0.1, 1.0 - along),
    }
}

/// How much to raise the colours so that the brightest part lights up well. A dark background
/// still gives softer lights than a bright one.
fn gain(frame: &Frame) -> f32 {
    let peak = frame.pixels.iter().flatten().fold(0.0f32, |a, &b| a.max(b));
    (0.95 / peak.max(0.01)).clamp(1.0, 2.5)
}

/// Lights wash out the soft colours of a screen, so they get purer and with the dark parts darker.
fn vivid(color: Rgb, gain: f32) -> Rgb {
    let grey = color.iter().fold(f32::MAX, |a, &b| a.min(b)) * 0.55;
    let top = color.iter().fold(0.0f32, |a, &b| a.max(b));
    let scale = if top > grey { top / (top - grey) } else { 1.0 };
    std::array::from_fn(|i| ((color[i] - grey) * scale * gain).clamp(0.0, 1.0).powf(1.8))
}

fn byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene(pixels: Vec<Rgb>, size: (usize, usize)) -> Scene {
        Scene {
            frame: Frame { size, pixels },
            turn: 0.0,
        }
    }

    #[test]
    fn finds_the_colour_of_each_place() {
        let (red, blue) = ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]);
        let s = scene(vec![red, blue], (2, 1));
        assert_eq!(s.at(0.0, 0.5), red);
        assert_eq!(s.at(1.0, 0.5), blue);
        assert_eq!(s.at(0.5, 0.5), [0.5, 0.0, 0.5]);
        assert_eq!(s.whole(), [0.5, 0.0, 0.5]);
        assert_eq!(Scene::default().strip(3), [0.0; 3]);
    }

    #[test]
    fn strips_go_around_without_jumps() {
        let mut last = edge(-0.01);
        for i in 0..=1000 {
            let now = edge(i as f32 / 1000.0);
            assert!((now.0 - last.0).abs() + (now.1 - last.1).abs() < 0.05);
            last = now;
        }
    }

    #[test]
    fn colours_stay_in_range_and_keep_their_hue() {
        assert_eq!(vivid([0.0; 3], 2.5), [0.0; 3]);
        assert_eq!(vivid([1.0; 3], 1.0), [1.0; 3]);
        let c = vivid([0.1, 0.4, 0.5], 1.9);
        assert!(c[0] < c[1] && c[1] < c[2] && c[2] <= 1.0);
        assert!(c[0] / c[2] < 0.1 / 0.5);
    }
}
