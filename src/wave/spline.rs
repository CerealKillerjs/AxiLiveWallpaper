//! The height field that shapes the ribbon.
//!
//! It gives the same numbers as `original/xmb/spline-reverse.ts`, which evaluates some 15,000 sines
//! per frame. Here every sine whose phase moves with time is split with
//! sin(a + b) = sin a · cos b + cos a · sin b, so the part that does not change is computed once.

use std::f64::consts::PI;

pub const WIDTH: usize = 256;
pub const HEIGHT: usize = 64;

const FLOW_SPEED: f64 = 0.18;
const TENSION: f64 = 0.12;
const DAMPING: f64 = 0.0001;
const LENGTH: f64 = 0.306001;
const SPACING: f64 = 407.658;
const PERTURBATION: f64 = 0.0998587;
const PERTURBATION_SCALE: f64 = 0.07;
const BLEND: f64 = 0.45;

const ENTRIES: usize = 361;
const ITERS: usize = 8;
const KERNEL: usize = ITERS * 8;
const DESCRIPTOR: usize = 0x2200;
const POINTS: usize = 28;
const SEGMENTS: usize = POINTS - 3;
const NORM_A: [f32; 4] = [0.39584, -0.0052389996, -0.58664495, 0.189007];
const NORM_B: [f32; 4] = [-0.003751, -0.57536095, 0.161975, 0.417137];

type Vec4 = [f32; 4];

/// A table entry before normalizing: `still + sin(phase) * s + cos(phase) * c` in each lane.
#[derive(Clone, Copy, Default)]
struct Entry {
    still: [f64; 4],
    s: [f64; 4],
    c: [f64; 4],
}

/// The five sines of the original for each control point, split into row and column.
const WAVES: usize = 5;
/// How much each one weighs in the control point.
const WEIGHTS: [f64; WAVES] = [
    0.2 * BLEND,
    0.025 * BLEND,
    0.014 * TENSION * (1.0 - BLEND),
    0.008 * (1.0 - BLEND),
    PERTURBATION * PERTURBATION_SCALE * (1.0 - BLEND),
];

pub struct Spline {
    entries: Box<[Entry]>,
    /// Kernel output, smoothed over frames.
    kernel: [Vec4; KERNEL],
    /// (weight · sin, weight · cos) of the column phase.
    columns: [[(f64, f64); WAVES]; POINTS],
    /// B-spline weights of each texel, by control point.
    basis: Box<[[f32; WIDTH]; 4]>,
    /// First texel of each spline segment.
    starts: [usize; SEGMENTS + 1],
}

impl Default for Spline {
    fn default() -> Self {
        Self::new()
    }
}

impl Spline {
    pub fn new() -> Self {
        let mut columns = [[(0.0, 0.0); WAVES]; POINTS];
        for (i, column) in columns.iter_mut().enumerate() {
            let x = i as f64 / (POINTS - 1) as f64;
            let phases = [
                x * 6.2,
                x * 4.8,
                x * PI * 1.3,
                x * PI * 2.8,
                x * (4.0 + LENGTH * 2.0) * (SPACING * 0.01),
            ];
            for (k, phase) in phases.into_iter().enumerate() {
                let (s, c) = phase.sin_cos();
                column[k] = (s * WEIGHTS[k], c * WEIGHTS[k]);
            }
        }

        let mut basis = Box::new([[0.0; WIDTH]; 4]);
        let mut starts = [WIDTH; SEGMENTS + 1];
        for xi in (0..WIDTH).rev() {
            let n = SEGMENTS as f64;
            let s = (xi as f64 / (WIDTH - 1) as f64 * n).min(n - 1e-6);
            let t = s.fract();
            let (t2, t3) = (t * t, t * t * t);
            basis[0][xi] = ((1.0 - 3.0 * t + 3.0 * t2 - t3) / 6.0) as f32;
            basis[1][xi] = ((4.0 - 6.0 * t2 + 3.0 * t3) / 6.0) as f32;
            basis[2][xi] = ((1.0 + 3.0 * t + 3.0 * t2 - 3.0 * t3) / 6.0) as f32;
            basis[3][xi] = (t3 / 6.0) as f32;
            starts[s as usize] = xi;
        }

        Self {
            entries: entries(),
            kernel: [[0.0; 4]; KERNEL],
            columns,
            basis,
            starts,
        }
    }

    /// Advances one frame and writes the height field for `time` seconds.
    pub fn write(&mut self, time: f64, out: &mut [f32; WIDTH * HEIGHT]) {
        self.step_kernel(time);
        let flow = time * FLOW_SPEED;
        for (row, texels) in out.as_chunks_mut::<WIDTH>().0.iter_mut().enumerate() {
            let points = self.control_points(row, flow);
            for seg in 0..SEGMENTS {
                let range = self.starts[seg]..self.starts[seg + 1];
                let [b0, b1, b2, b3] = &*self.basis;
                let (b0, b1, b2, b3) = (
                    &b0[range.clone()],
                    &b1[range.clone()],
                    &b2[range.clone()],
                    &b3[range.clone()],
                );
                for (i, texel) in texels[range].iter_mut().enumerate() {
                    *texel = b0[i] * points[seg]
                        + b1[i] * points[seg + 1]
                        + b2[i] * points[seg + 2]
                        + b3[i] * points[seg + 3];
                }
            }
        }
    }

    fn control_points(&self, row: usize, flow: f64) -> [f32; POINTS] {
        let z = row as f64 / (HEIGHT - 1) as f64 * 2.0 - 1.0;
        let rows = [
            (flow * 0.25 + z * 1.7).sin_cos(),
            // This one is a cosine: cos(a) = sin(a + π/2).
            (z * 7.0 + flow * 0.09 + PI / 2.0).sin_cos(),
            (z * 0.8 - flow * 0.25).sin_cos(),
            (-z * 1.2 + flow * 0.15).sin_cos(),
            ((z * 4.0 - flow * 0.6) * (SPACING * 0.01)).sin_cos(),
        ];
        std::array::from_fn(|i| {
            let at = row as f64 * 0.93 + i as f64 * 0.61 + flow * 0.35;
            let k0 = (at.floor() as i64).rem_euclid(KERNEL as i64) as usize;
            let (a, b, t) = (&self.kernel[k0], &self.kernel[(k0 + 1) % KERNEL], at - at.floor());
            let lane = |l: usize| a[l] as f64 * (1.0 - t) + b[l] as f64 * t;
            let core = lane(0) * 0.45 + lane(1) * 0.25 + lane(2) * 0.2 + lane(3) * 0.1;
            let mut point = core * 0.04 * BLEND;
            for (&(row_sin, row_cos), &(sin, cos)) in rows.iter().zip(&self.columns[i]) {
                point += row_sin * cos + row_cos * sin;
            }
            point as f32
        })
    }

    fn step_kernel(&mut self, time: f64) {
        let (sin, cos) = (time * FLOW_SPEED * 0.65 * 0.23).sin_cos();
        for iter in 0..ITERS {
            let phase = time * 0.45 + iter as f64 * 0.37;
            let v: [Vec4; 4] = std::array::from_fn(|lane| {
                let word = (lane * 0x11 + iter * 0x13) & 0xff;
                let base = (19 * (word >> 4) + (word & 0xf)) % ENTRIES;
                let offset = (phase + lane as f64 * 0.77).sin() * 0.006 * ENTRIES as f64;
                self.sample((base as f64 + offset).rem_euclid(ENTRIES as f64), sin, cos)
            });
            let a = 0.5 + 0.5 * (phase * 0.7).sin();
            let b = 0.5 + 0.5 * (phase * 0.9).cos();
            let stores = [
                mix(&v[0], &v[1], a),
                mix(&v[1], &v[2], b),
                mix(&v[2], &v[3], a),
                mix(&v[3], &v[0], b),
                sub(&v[1], &v[0]),
                sub(&v[2], &v[1]),
                sub(&v[3], &v[2]),
                sub(&v[0], &v[3]),
            ];
            for (kept, new) in self.kernel[iter * 8..].iter_mut().zip(&stores) {
                *kept = mix(new, kept, 0.84);
            }
        }
    }

    /// The table between two entries. Only the entries the kernel asks for are computed.
    fn sample(&self, at: f64, sin: f64, cos: f64) -> Vec4 {
        let i = at as usize % ENTRIES;
        let row = |i: usize| -> Vec4 {
            let e = &self.entries[i];
            std::array::from_fn(|l| {
                let raw = e.still[l] + e.s[l] * sin + e.c[l] * cos;
                let b = NORM_B[l] as f64;
                let denom = b.abs().max(0.05).copysign(b);
                ((raw - NORM_A[l] as f64) / denom * 0.08).tanh() as f32
            })
        };
        mix(&row(i), &row((i + 1) % ENTRIES), at.fract())
    }
}

fn mix(a: &Vec4, b: &Vec4, t: f64) -> Vec4 {
    std::array::from_fn(|i| (a[i] as f64 * (1.0 - t) + b[i] as f64 * t) as f32)
}

fn sub(a: &Vec4, b: &Vec4) -> Vec4 {
    std::array::from_fn(|i| a[i] - b[i])
}

fn entries() -> Box<[Entry]> {
    let descriptor: Vec<u8> = (0..DESCRIPTOR)
        .map(|i| {
            let f = i as f64 / DESCRIPTOR as f64;
            let wave = (f * 97.0 * (0.3 + LENGTH)).sin() * 0.5
                + (f * 211.0 * (0.15 + TENSION * 3.0)).sin() * 0.3
                + (f * 17.0 * (0.2 + PERTURBATION_SCALE * 2.0)).sin() * 0.2;
            let hash = (i as f64 * 13.37 + 1337.0 * 0.01).sin() * 43758.5453123;
            let noise = (hash - hash.floor()) * 2.0 - 1.0;
            let v = ((wave * 0.7 + noise * 0.35 + 1.0) * 0.5).clamp(0.0, 1.0);
            (v * 255.0) as u8
        })
        .collect();
    // The original keeps these four in a Float32Array.
    let blend = [DAMPING, LENGTH, TENSION, SPACING * 0.001].map(|v| v as f32 as f64);
    (0..ENTRIES)
        .map(|entry| {
            let base = entry * 0x130 % DESCRIPTOR;
            let mut e = Entry::default();
            for (block, weight) in blend.into_iter().enumerate() {
                for lane in 0..4 {
                    let byte = descriptor[(base + block * 16 + lane * 4 + entry % 7) % DESCRIPTOR];
                    let centered = byte as f64 / 255.0 * 2.0 - 1.0;
                    let (s, c) = (entry as f64 * 0.07 + block as f64 * 0.91 + lane as f64 * 1.37).sin_cos();
                    e.still[lane] += weight * centered * 0.75;
                    e.s[lane] += weight * c * 0.25;
                    e.c[lane] += weight * s * 0.25;
                }
            }
            e
        })
        .collect()
}
