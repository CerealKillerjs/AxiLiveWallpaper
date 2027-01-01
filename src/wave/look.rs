//! What the wave looks like at a given moment: colours, entrance and light dust.
//! Follows evaluate.ts, clock.ts, intro.ts and particle-field.ts in `original/`.

pub const ENVIRONMENTS: [&str; 12] = [
    "auto",
    "yoake",
    "day",
    "higure",
    "night",
    "black",
    "bright",
    "coldboot1",
    "gameboot1",
    "initial_setting",
    "welcome1",
    "music_1",
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// 1 to 12, or `DRIFT` for the colours of the other background.
    pub month: u32,
    /// Index in `ENVIRONMENTS`.
    pub environment: usize,
    pub particles: bool,
    /// 30, 60, or 0 for the refresh rate of the screen.
    pub fps: u32,
}

struct Plate {
    angle: f64,
    start: [f64; 3],
    end: [f64; 3],
}

const fn plate(angle: f64, start: [f64; 3], end: [f64; 3]) -> Plate {
    Plate { angle, start, end }
}

/// Not a month: the petrol blue of Deriva.
pub const DRIFT: u32 = 13;

/// Day and night colours of each month, from `original/wave-params-ps3.json`, and of `DRIFT`.
#[rustfmt::skip]
const MONTHS: [[Plate; 2]; DRIFT as usize] = [
    [plate(90.25, [0.773, 0.773, 0.773], [0.788, 0.788, 0.788]), plate(89.75, [0.710, 0.710, 0.710], [0.0, 0.0, 0.0])],
    [plate(67.0, [0.796, 0.620, 0.051], [0.859, 0.839, 0.161]), plate(93.75, [0.776, 0.737, 0.502], [0.0, 0.0, 0.0])],
    [plate(106.0, [0.557, 0.745, 0.157], [0.408, 0.659, 0.086]), plate(90.25, [0.596, 0.667, 0.443], [0.0, 0.0, 0.0])],
    [plate(136.75, [0.847, 0.714, 0.714], [0.906, 0.259, 0.459]), plate(90.25, [0.831, 0.682, 0.714], [0.039, 0.031, 0.031])],
    [plate(1.5, [0.075, 0.424, 0.075], [0.094, 0.612, 0.094]), plate(116.0, [0.188, 0.463, 0.188], [0.043, 0.012, 0.043])],
    [plate(148.75, [0.776, 0.471, 0.933], [0.404, 0.302, 0.631]), plate(91.0, [0.820, 0.639, 0.882], [0.0, 0.0, 0.0])],
    [plate(26.5, [0.0, 0.655, 0.573], [0.039, 0.941, 0.937]), plate(109.75, [0.063, 0.506, 0.486], [0.067, 0.0, 0.0])],
    [plate(62.5, [0.0, 0.0, 0.373], [0.129, 0.851, 1.0]), plate(69.5, [0.078, 0.624, 0.690], [0.0, 0.0, 0.122])],
    [plate(148.5, [0.573, 0.173, 0.608], [0.851, 0.384, 0.925]), plate(51.0, [0.455, 0.0, 0.600], [0.047, 0.0, 0.043])],
    [plate(128.5, [0.890, 0.592, 0.059], [0.878, 0.733, 0.008]), plate(89.75, [0.847, 0.557, 0.0], [0.0, 0.0, 0.0])],
    [plate(90.0, [0.451, 0.267, 0.078], [0.604, 0.463, 0.184]), plate(90.0, [0.514, 0.337, 0.125], [0.071, 0.078, 0.067])],
    [plate(170.5, [0.925, 0.267, 0.176], [0.839, 0.247, 0.169]), plate(118.25, [0.616, 0.231, 0.173], [0.0, 0.0, 0.012])],
    [plate(62.0, [0.090, 0.345, 0.455], [0.290, 0.600, 0.715]), plate(56.0, [0.165, 0.440, 0.565], [0.016, 0.085, 0.140])],
];

/// Background and ribbon settings for one moment.
#[derive(Clone, Copy, Debug)]
pub struct Shade {
    pub start: [f64; 3],
    pub end: [f64; 3],
    pub dir: [f64; 2],
    pub t_min: f64,
    pub t_span: f64,
    pub brightness: f64,
    pub fresnel_scale: f64,
}

/// The environment for this hour, and how much of the night there is in it, from 0 to 1.
fn environment(look: &Look, hour: f64) -> (&'static str, f64) {
    // Dawn is 4 to 6 and dusk 18 to 20.
    let night_blend = match hour {
        h if !(4.0..20.0).contains(&h) => 1.0,
        h if h < 6.0 => 1.0 - (h - 4.0) / 2.0,
        h if h >= 18.0 => (h - 18.0) / 2.0,
        _ => 0.0,
    };
    let environment = match ENVIRONMENTS[look.environment] {
        "auto" => match hour {
            h if !(4.0..20.0).contains(&h) => "night",
            h if h < 6.0 => "yoake",
            h if h < 16.0 => "day",
            _ => "higure",
        },
        other => other,
    };
    let blend = match environment {
        "night" => 1.0,
        "yoake" | "higure" => night_blend,
        _ => 0.0,
    };
    (environment, blend)
}

/// How much of the night there is for a background with only day and night, from 0 to 1.
pub fn night(look: &Look, hour: f64) -> f64 {
    environment(look, hour).1
}

/// `hour` is the local time, with minutes as a fraction.
pub fn shade(look: &Look, hour: f64) -> Shade {
    let (environment, blend) = environment(look, hour);
    let [day, night] = &MONTHS[look.month as usize - 1];
    let mix = |a: f64, b: f64| a * (1.0 - blend) + b * blend;
    let mix3 = |a: &[f64; 3], b: &[f64; 3]| std::array::from_fn(|i| mix(a[i], b[i]));
    let (y, x) = mix(day.angle, night.angle).to_radians().sin_cos();
    let corners = [0.0, x, y, x + y];
    let t_min = corners.into_iter().fold(f64::INFINITY, f64::min);
    let t_max = corners.into_iter().fold(f64::NEG_INFINITY, f64::max);
    let (brightness, fresnel_scale) = if environment == "night" {
        (0.9, 0.55)
    } else {
        (0.98, 0.5)
    };
    Shade {
        start: mix3(&day.start, &night.start),
        end: mix3(&day.end, &night.end),
        dir: [x, y],
        t_min,
        t_span: (t_max - t_min).max(1e-6),
        brightness,
        fresnel_scale,
    }
}

const FADE_MS: f64 = 450.0;
const SWEEP_MS: f64 = 2400.0;
pub const ENTRANCE_MS: f64 = FADE_MS + SWEEP_MS;

/// The background fades in and then the ribbon sweeps in from the right: (fade, reveal).
pub fn entrance(ms: f64) -> (f64, f64) {
    let a = (ms / FADE_MS).clamp(0.0, 1.0);
    let b = ((ms - FADE_MS) / SWEEP_MS).clamp(0.0, 1.0);
    (a * a * (3.0 - 2.0 * a), b * b * b * (b * (b * 6.0 - 15.0) + 10.0))
}

pub const SPARKS: usize = 1500;

/// Position and size of each mote of light dust.
pub fn sparks() -> Vec<[f32; 3]> {
    let hash = |n: u32| {
        let mut x = n.wrapping_mul(0x9e3779b1);
        x = (x ^ (x >> 16)).wrapping_mul(0x7feb352d);
        x = (x ^ (x >> 15)).wrapping_mul(0x846ca68b);
        (x ^ (x >> 16)) as f64 / 4294967296.0
    };
    (0..SPARKS as u32)
        .map(|i| {
            [
                hash(i + 1) as f32,
                hash(i.wrapping_add(0x85ebca6b)) as f32,
                (hash(i.wrapping_add(0xc2b2ae35)).powi(8) + 0.1) as f32,
            ]
        })
        .collect()
}
