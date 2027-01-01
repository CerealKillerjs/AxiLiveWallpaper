//! Ciudad de datos: a flight over a city of glass blocks in fog. The shader makes the city, and
//! this tells it where we are.

use crate::{
    drift::world::ease,
    film::{self, Detail, shader},
};

/// Blocks per second.
pub(crate) const SPEED: f64 = 0.42;
/// The shader loses precision with time, so after these seconds the flight starts again. The
/// picture fades out and in meanwhile, which takes `DIP` seconds each.
const LAP: f64 = 7200.0;
const DIP: f64 = 2.5;

/// Same layout as `cbuffer Moment` in city.hlsl.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Moment {
    /// Width, height, time and frame of the grain.
    screen: [f32; 4],
    /// First row of blocks, and how far we are into it.
    place: [f32; 4],
    /// Fade and night.
    fade: [f32; 4],
    /// Size of the texture being drawn.
    target: [f32; 4],
}

impl film::Moment for Moment {
    const SCENES: &[&[u8]] = &[
        shader!("CityScenePS"),
        shader!("CitySceneLightPS"),
        shader!("CitySceneLeastPS"),
    ];
    #[rustfmt::skip]
    const DETAILS: &[Detail] = &[
        Detail { divide: 2, scene: 0, fine: true },
        Detail { divide: 2, scene: 1, fine: false },
        Detail { divide: 3, scene: 2, fine: false },
        Detail { divide: 4, scene: 2, fine: false },
    ];

    fn target(&mut self) -> &mut [f32; 4] {
        &mut self.target
    }
}

pub struct City {
    time: f64,
    /// It has started again, so the beginning fades in. The first time the player does it.
    again: bool,
}

impl City {
    /// Each `seed` starts over another part of the city, with at least an hour before the end.
    pub fn new(seed: u32) -> Self {
        Self::at(seed as f64 % (LAP / 2.0))
    }

    pub fn at(time: f64) -> Self {
        Self { time, again: false }
    }

    pub fn advance(&mut self, seconds: f64) {
        self.time += seconds;
        if self.time >= LAP {
            self.time %= LAP;
            self.again = true;
        }
    }

    pub(crate) fn time(&self) -> f64 {
        self.time
    }

    /// Nothing of starting again falls in the next `seconds`.
    pub(crate) fn steady(&self, seconds: f64) -> bool {
        (!self.again || self.time > DIP) && self.time + seconds < LAP - DIP
    }

    /// What the shader needs. `night` goes from 0 to 1.
    pub fn moment(&self, night: f64, fade: f64, size: (u32, u32)) -> Moment {
        let t = self.time;
        let way = t * SPEED;
        let begin = if self.again { ease(t / DIP) } else { 1.0 };
        let dip = begin * ease((LAP - t) / DIP);
        Moment {
            screen: [
                size.0 as f32,
                size.1 as f32,
                t as f32,
                ((t * 24.0).floor() % 240.0) as f32,
            ],
            place: [way.floor() as f32, way.fract() as f32, 0.0, 0.0],
            fade: [(fade * dip) as f32, night as f32, 0.0, 0.0],
            target: [0.0; 4],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (u32, u32) = (1920, 1080);

    #[test]
    fn the_flight_is_even() {
        let mut city = City::at(3000.0);
        let way = |m: Moment| m.place[0] as f64 + m.place[1] as f64;
        let mut before = way(city.moment(0.0, 1.0, SIZE));
        for _ in 0..60 * 10 {
            city.advance(1.0 / 60.0);
            let now = way(city.moment(0.0, 1.0, SIZE));
            assert!((now - before - SPEED / 60.0).abs() < 1e-6);
            before = now;
        }
    }

    #[test]
    fn starting_again_happens_in_the_dark() {
        let mut city = City::at(LAP - 5.0);
        let fade = |c: &City| c.moment(0.0, 1.0, SIZE).fade[0];
        assert_eq!(fade(&city), 1.0);
        let (mut before, mut again) = (city.time, false);
        for _ in 0..60 * 10 {
            city.advance(1.0 / 60.0);
            if city.time < before {
                again = true;
                assert!(fade(&city) < 0.01);
            }
            before = city.time;
        }
        assert!(again);
        assert_eq!(fade(&city), 1.0);
    }

    #[test]
    fn starts_with_time_ahead() {
        for seed in [0, 7, u32::MAX] {
            let city = City::new(seed);
            assert!(city.time < LAP / 2.0);
            assert_eq!(city.moment(0.0, 1.0, SIZE).fade[0], 1.0);
        }
    }
}
