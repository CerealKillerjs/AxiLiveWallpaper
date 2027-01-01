//! Túnel: a slow flight inside of the wave, which closes around us. The shader makes the silk and the
//! threads, and this tells it where we are. Everything depends only on the time.

use std::f64::consts::TAU;

use crate::{
    drift::world::ease,
    film::{self, Detail, shader},
};

/// Units per second. The silk repeats after `LOOP` of them.
const SPEED: f64 = 1.7;
const LOOP: f64 = 96.0;

/// Same layout as `cbuffer Moment` in tunnel.hlsl.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Moment {
    /// Width, height, time and frame of the grain.
    pub(crate) screen: [f32; 4],
    /// Where the camera is and where it leans, as in Deriva.
    pub(crate) camera: [f32; 4],
    /// Fade, how much silk there is, and how much the threads sway.
    pub(crate) look: [f32; 4],
    /// Size of the texture being drawn.
    target: [f32; 4],
    /// How it bends, how far we have gone, its turn, and the ring of light.
    pub(crate) way: [[f32; 4]; 2],
}

impl film::Moment for Moment {
    const SCENES: &[&[u8]] = &[shader!("TunnelScenePS")];
    #[rustfmt::skip]
    const DETAILS: &[Detail] = &[
        Detail { divide: 1, scene: 0, fine: false },
        Detail { divide: 2, scene: 0, fine: false },
        Detail { divide: 3, scene: 0, fine: false },
        Detail { divide: 4, scene: 0, fine: false },
    ];
    const LENS: bool = false;
    const LAST: &[u8] = shader!("TunnelFinalPS");

    fn target(&mut self) -> &mut [f32; 4] {
        &mut self.target
    }
}

#[derive(Clone)]
pub struct Tunnel {
    pub(crate) time: f64,
}

impl Tunnel {
    /// Each `seed` starts at another point of the way.
    pub fn new(seed: u32) -> Self {
        Self {
            time: 20.0 + seed as f64 % 3000.0,
        }
    }

    pub fn advance(&mut self, seconds: f64) {
        self.time += seconds;
    }

    /// The twelve threads have turned this much around us at the time `t`.
    pub(crate) fn turn(t: f64) -> f64 {
        t * 0.011 + 0.22 * (t * 0.037).sin()
    }

    pub fn moment(&self, fade: f64, size: (u32, u32)) -> Moment {
        let t = self.time;
        let wave = |speed: f64, from: f64| (t * speed + from).sin();
        // Now and then a ring of light comes from the end.
        let beat = (t / 17.0).fract();
        Moment {
            screen: [
                size.0 as f32,
                size.1 as f32,
                (t % 4000.0) as f32,
                ((t * 24.0).floor() % 240.0) as f32,
            ],
            camera: [0.0, 0.0, 0.030 * wave(0.061, 0.0), 0.022 * wave(0.049, 2.0)].map(|v| v as f32),
            look: [fade as f32, 1.0, 1.0, 0.0],
            target: [0.0; 4],
            way: [
                [
                    0.0125 * wave(0.047, 0.0) + 0.0055 * wave(0.083, 1.3),
                    0.0080 * wave(0.039, 2.1) + 0.0040 * wave(0.071, 0.0),
                    -0.00011 * wave(0.031, 0.6),
                    0.00008 * wave(0.053, 2.4),
                ],
                [
                    (t * SPEED) % LOOP,
                    Self::turn(t).rem_euclid(TAU),
                    62.0 - 76.0 * beat,
                    0.55 * ease(beat / 0.15),
                ],
            ]
            .map(|row| row.map(|v| v as f32)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_jumps() {
        let mut tunnel = Tunnel { time: 3950.0 };
        let read = |t: &Tunnel| t.moment(1.0, (1920, 1080));
        let mut before = read(&tunnel);
        for _ in 0..60 * 120 {
            tunnel.advance(1.0 / 60.0);
            let now = read(&tunnel);
            for i in 0..4 {
                assert!((now.way[0][i] - before.way[0][i]).abs() < 1e-4);
                assert!((now.camera[i] - before.camera[i]).abs() < 1e-3);
            }
            let around = |a: f32, b: f32, lap: f64| {
                let d = (a - b).abs() as f64;
                d.min(lap - d)
            };
            assert!(around(now.way[1][0], before.way[1][0], LOOP) < 0.03);
            assert!(around(now.way[1][1], before.way[1][1], TAU) < 0.001);
            // The ring only starts again when it does not shine.
            let ring = (now.way[1][2] - before.way[1][2]).abs();
            assert!(ring < 0.1 || now.way[1][3] < 0.001);
            before = now;
        }
    }
}
