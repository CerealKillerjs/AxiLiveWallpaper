//! The shapes that the backgrounds share while one turns into the next: the camera that goes from
//! Deriva to the city, the blocks of the city, its roofs that swell, and the ribbon that curls up.

use crate::{
    drift::world::{self, BARS, V, ease},
    film::{self, Detail, shader},
    tunnel,
    wave::renderer::Change,
};

/// Seconds that each change takes.
pub const LONG: f64 = 13.0;
/// Blocks per second, as in the city.
pub const SPEED: f64 = crate::city::SPEED;

/// Cells of the city on each side of the table that tells how far they have come out of the ground.
pub const CELLS: usize = 64;

/// For each cell of the city, around where we are: how far it has come out of the ground, and how
/// solid it is.
pub type Ground = [[f32; 2]; CELLS * CELLS];

/// Same layout as `cbuffer Moment` in change.hlsl.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Moment {
    pub base: world::Moment,
    pub view: [[f32; 4]; 4],
    /// Width of the view, extra fog, how much of the sky has come, and how far the change is.
    pub look: [f32; 4],
    pub towers: [[f32; 4]; BARS],
    pub landings: [[f32; 4]; BARS],
}

impl film::Moment for Moment {
    const SCENES: &[&[u8]] = &[
        shader!("ChangeScenePS"),
        shader!("ChangeSceneLightPS"),
        shader!("ChangeSceneLeastPS"),
    ];
    #[rustfmt::skip]
    const DETAILS: &[Detail] = &[
        Detail { divide: 2, scene: 0, fine: true },
        Detail { divide: 2, scene: 1, fine: false },
        Detail { divide: 3, scene: 2, fine: false },
        Detail { divide: 4, scene: 2, fine: false },
    ];

    fn target(&mut self) -> &mut [f32; 4] {
        &mut self.base.target
    }
}

pub fn mix(a: f64, b: f64, k: f64) -> f64 {
    a + (b - a) * k
}

pub fn mix3(a: V, b: V, k: f64) -> V {
    std::array::from_fn(|i| mix(a[i], b[i], k))
}

/// From 0 to 1, softly, while `u` goes from `from` to `to`.
pub fn part(u: f64, from: f64, to: f64) -> f64 {
    ease((u - from) / (to - from))
}

// ---- The same numbers that the shader gives to each cell of the city, with its precision.

pub fn hash(x: f64, y: f64) -> f64 {
    let fract = |v: f32| v - v.floor();
    let (a, b) = (fract(x as f32 * 0.1031), fract(y as f32 * 0.1031));
    let d = a * (b + 33.33) + b * (a + 33.33) + a * (a + 33.33);
    fract((a + d + b + d) * (a + d)) as f64
}

fn noise(x: f64, y: f64) -> f64 {
    let (i, j) = (x.floor(), y.floor());
    let (f, g) = (ease(x - i), ease(y - j));
    mix(
        mix(hash(i, j), hash(i + 1.0, j), f),
        mix(hash(i, j + 1.0), hash(i + 1.0, j + 1.0), f),
        g,
    )
}

/// The block in a cell of the city.
#[derive(Clone, Copy)]
pub struct Tower {
    pub cell: (i64, i64),
    pub top: f64,
    /// Half sizes of its foot.
    pub half: [f64; 2],
    /// It is there, and it is a single box.
    pub plain: bool,
}

impl Tower {
    pub fn at(x: i64, z: i64) -> Self {
        let cell = (x, z);
        let (x, z) = (x as f64, z as f64);
        let (n, n2) = (hash(x + 0.5, z + 0.5), hash(x + 19.3, z + 19.3));
        let zone = noise(x * 0.16 + 9.0, z * 0.16 + 9.0);
        let tall = part((x - 0.5).abs(), 3.0, 8.0) * part(zone, 0.42, 0.75);
        let top = 0.16 + 1.3 * n * n * (0.45 + zone) + tall * (0.6 + 3.1 * n2 * n);
        Self {
            cell,
            top,
            half: [0.23 + 0.18 * n2, 0.23 + 0.18 * hash(x + 41.7, z + 41.7)],
            // A little away from the limits of the shader, which rounds in its own way.
            plain: n > 0.19 && !(n2 > 0.47 && top > 0.5),
        }
    }

    pub fn x(&self) -> f64 {
        self.cell.0 as f64 + 0.5
    }

    pub fn z(&self) -> f64 {
        self.cell.1 as f64 + 0.5
    }
}

/// Place of a cell in the table, which repeats.
pub fn index(x: i64, z: i64) -> usize {
    let side = CELLS as i64;
    (z.rem_euclid(side) * side + x.rem_euclid(side)) as usize
}

/// It looks down the shaft of Deriva, dives, and pulls up until it flies over the city. To become
/// the wave it then comes down until it sees the roofs from the side.
#[derive(Clone, Copy)]
pub struct Camera {
    pub at: V,
    /// Where its right, its down and its front point to, in the city.
    pub axes: [V; 3],
}

impl Camera {
    /// `t` is the time of the city, `u` how far Deriva has become the city, and `down` how far the
    /// camera has come down for the wave.
    pub fn new(t: f64, u: f64, down: f64) -> Self {
        let e = part(u, 0.0, 0.76);
        let yaw = 0.17 * (t * 0.031).sin();
        let roll = 0.045 * (t * 0.031 + 1.2).sin();
        let last = -0.30 + 0.045 * (t * 0.047).sin();
        let pitch = mix(-1.45, last, part(u, 0.10, 0.84));
        let low = 2.75 + 0.3 * (t * 0.041).sin();
        let high = low + 12.0 * (1.0 - e);
        // It keeps looking at the place where the bars land.
        let back = 0.75 * (low / (-last).tan() - high / (-pitch).tan());
        let (tilt, up) = (mix(pitch, -0.05, down), mix(high, 1.55, down));
        let aim = |x: f64, y: f64, z: f64| -> V {
            let (x, y) = (x * roll.cos() - y * roll.sin(), -(x * roll.sin() + y * roll.cos()));
            let (y, z) = (y * tilt.cos() + z * tilt.sin(), z * tilt.cos() - y * tilt.sin());
            [x * yaw.cos() + z * yaw.sin(), y, z * yaw.cos() - x * yaw.sin()]
        };
        Self {
            at: [0.5 + (t * 0.037).sin(), up, t * SPEED + back],
            axes: [aim(1.0, 0.0, 0.0), aim(0.0, 1.0, 0.0), aim(0.0, 0.0, 1.0)],
        }
    }

    pub fn turned(&self, v: V) -> V {
        let flat = world::add(self.axes[0].map(|k| k * v[0]), self.axes[1], v[1]);
        world::add(flat, self.axes[2], v[2])
    }

    pub fn to_city(self, p: V) -> V {
        world::add(self.at, self.turned(p), 1.0)
    }

    pub fn to_eye(self, p: V) -> V {
        let d = world::add(p, self.at, -1.0);
        self.axes.map(|a| world::dot(a, d))
    }

    /// First row of blocks, apart from the rest so that the shader stays exact.
    pub fn row(&self) -> f64 {
        self.at[2].floor()
    }

    pub fn rows(&self) -> [[f32; 4]; 4] {
        let [x, y, z] = self.axes;
        let at = [self.at[0], self.at[1], self.at[2] - self.row()];
        [
            world::four(x, 0.0),
            world::four(y, 0.0),
            world::four(z, 0.0),
            world::four(at, self.row()),
        ]
    }
}

/// Width of the view for a height of 1, on its way from Deriva to the city.
pub fn width(size: (u32, u32), k: f64) -> f64 {
    let tall = size.1 as f64 / size.0 as f64;
    mix(
        1.24 * (1.25 * tall).clamp(1.0, 1.9),
        1.08 * (1.2 * tall).clamp(1.0, 1.7),
        k,
    )
}

/// Width, height, time and frame of the grain.
pub fn screen(size: (u32, u32), t: f64) -> [f32; 4] {
    [
        size.0 as f32,
        size.1 as f32,
        t as f32,
        ((t * 24.0).floor() % 240.0) as f32,
    ]
}

// ---- The city turns into the wave: a swell comes from the horizon and moves the roofs, until they
// make a sheet, which is then the ribbon.

fn swell_phase(t: f64) -> [f64; 3] {
    [t * 0.55, -t * 0.95, t * 0.70].map(|v| v % std::f64::consts::TAU)
}

/// The height of the swell over a place of the city, as in wave.hlsl.
fn swell(x: f64, z: f64, a: [f64; 3]) -> f64 {
    0.72 + 0.26 * (x * 0.52 + a[0]).sin() + 0.20 * (z * 0.40 + a[1]).sin() + 0.10 * ((x + z) * 0.83 + a[2]).sin()
}

/// The city at its time `t`, `u` of the way to the wave.
pub fn swelling(t: f64, u: f64, night: f64, size: (u32, u32), ground: &mut Ground) -> (Moment, Change) {
    let camera = Camera::new(t, 1.0, part(u, 0.30, 0.86));
    let phase = swell_phase(t);
    let solid = 1.0 - part(u, 0.34, 0.54);
    let first = camera.at[2].floor() as i64 - 4;
    for z in first..first + CELLS as i64 {
        for x in -(CELLS as i64) / 2..CELLS as i64 / 2 {
            let tower = Tower::at(x, z);
            let far = (x as f64 - camera.at[0]).hypot(z as f64 - camera.at[2]).min(30.0) / 30.0;
            let k = part(u, 0.06 * (1.0 - far), 0.32 - 0.12 * far);
            let swollen = (swell(tower.x(), tower.z(), phase) - 0.03).max(0.05);
            ground[index(x, z)] = [mix(1.0, swollen / tower.top, k) as f32, solid as f32];
        }
    }
    let wide = width(size, 1.0);
    let mut moment = Moment {
        view: camera.rows(),
        look: [wide as f32, (0.35 * part(u, 0.34, 0.80).powi(2)) as f32, 1.0, 1.0],
        ..Default::default()
    };
    moment.base.screen = screen(size, t);
    moment.base.fade = [1.0, night as f32, 0.0, 0.0];

    let body = 1.0 - part(u, 0.50, 0.94);
    let shown = part(u, 0.16, 0.40);
    // The shader counts the rows from the first one.
    let row = camera.row();
    let wrap = |v: f64| v.rem_euclid(std::f64::consts::TAU);
    let change = Change {
        kind: 1.0,
        width: wide as f32,
        aspect: size.0 as f32 / size.1 as f32,
        fold: ((u - 0.40) / 0.58).clamp(0.0, 1.0) as f32,
        view: moment.view,
        swell: [
            phase[0] as f32,
            wrap(phase[1] + row * 0.40) as f32,
            wrap(phase[2] + row * 0.83) as f32,
            0.0,
        ],
        shown: shown as f32,
        gleam: (1.0 + 0.8 * body) as f32,
        white: (0.13 * body * shown) as f32,
        cover: part(u, 0.40, 0.85) as f32,
        ..Default::default()
    };
    (moment, change)
}

// ---- The wave turns into the tunnel: the camera goes round until it looks along the ribbon, which
// curls up around us, and from then on it is the middle sheet of the tunnel.

/// The ribbon `u` of the way to the `tunnel`, which is at `time`.
pub fn curling(tunnel: &tunnel::Moment, time: f64, u: f64, size: (u32, u32)) -> Change {
    let glass = part(u, 0.10, 0.42);
    let settled = part(u, 0.40, 0.58);
    let bank = 0.30 * (std::f64::consts::PI * (u / 0.54).min(1.0)).sin();
    let four = |v: [f64; 4]| v.map(|v| v as f32);
    Change {
        kind: 2.0,
        width: width(size, 0.0) as f32,
        aspect: size.0 as f32 / size.1 as f32,
        camera: tunnel.camera,
        turn: four([
            std::f64::consts::FRAC_PI_2 * part(u, 0.02, 0.43),
            part(u, 0.14, 0.52),
            part(u, 0.02, 0.41),
            part(u, 0.04, 0.43),
        ]),
        roll: four([
            bank,
            44.0 * (u - 0.06).max(0.0).powf(1.5),
            settled,
            part(u, 0.13, 0.22) * (1.0 - part(u, 0.50, 0.58)),
        ]),
        body: four([
            -4.0 * part(u, 0.15, 0.48),
            0.75 * glass,
            part(u, 0.0, 0.14),
            part(u, 0.44, 0.72),
        ]),
        threads: four([
            time % 4000.0,
            part(u, 0.06, 0.46) * (1.0 - part(u, 0.72, 0.94)),
            part(u, 0.18, 0.46),
            0.0,
        ]),
        way: tunnel.way,
        shown: 1.0,
        gleam: (1.0 + 0.8 * glass) as f32,
        white: (0.10 * glass * (1.0 - settled)) as f32,
        cover: (1.0 - part(u, 0.50, 0.86)) as f32,
        ..Default::default()
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (u32, u32) = (2560, 1440);

    #[test]
    fn the_ribbon_starts_as_it_was_and_ends_as_the_tunnel() {
        let tunnel = tunnel::Tunnel::new(7);
        let moment = tunnel.moment(1.0, SIZE);
        let start = curling(&moment, tunnel.time, 0.0, SIZE);
        assert_eq!(
            (start.turn, start.roll, start.body),
            ([0.0; 4], [0.0; 4], [-0.0, 0.0, 0.0, 0.0])
        );
        assert_eq!(
            (start.cover, start.gleam, start.white, start.threads[1]),
            (1.0, 1.0, 0.0, 0.0)
        );
        let end = curling(&moment, tunnel.time, 1.0, SIZE);
        // Nothing of the ribbon is left, and it is where the middle sheet of the tunnel is.
        assert_eq!((end.cover, end.body[3], end.threads[1]), (0.0, 1.0, 0.0));
        assert_eq!(
            (end.turn[1..].to_vec(), end.roll[2], end.body[0]),
            (vec![1.0; 3], 1.0, -4.0)
        );
        assert!(end.roll[0].abs() < 1e-6);
    }
    #[test]
    fn the_city_starts_as_it_was_and_ends_as_the_ribbon() {
        let mut ground = [[0.0; 2]; CELLS * CELLS];
        let (start, change) = swelling(1500.0, 0.0, 0.3, SIZE, &mut ground);
        assert_eq!(start.look[1], 0.0);
        assert_eq!((change.shown, change.cover, change.fold), (0.0, 0.0, 0.0));
        assert!(ground.iter().all(|g| *g == [1.0, 1.0]));
        let (_, change) = swelling(1513.0, 1.0, 0.3, SIZE, &mut ground);
        assert_eq!((change.shown, change.cover, change.fold), (1.0, 1.0, 1.0));
        assert_eq!((change.gleam, change.white), (1.0, 0.0));
    }
}
