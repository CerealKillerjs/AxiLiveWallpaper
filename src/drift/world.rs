//! Where the bars and the lights of Deriva are. The bars have weight: they fall towards the
//! viewer, bump into each other and form again in the distance.

pub const BARS: usize = 12;
pub const LIGHTS: usize = 5;
/// Points in the wake of each light.
pub const TRAIL: usize = 8;

pub(crate) type V = [f64; 3];

/// Same layout as `cbuffer Moment` in drift.hlsl.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Moment {
    /// Width, height, time and frame of the grain.
    pub screen: [f32; 4],
    pub camera: [f32; 4],
    /// And how much of the blur is missing.
    pub fade: [f32; 4],
    /// Size of the texture being drawn.
    pub target: [f32; 4],
    pub bars: [[[f32; 4]; 4]; BARS],
    pub wakes: [[[f32; 4]; TRAIL]; LIGHTS],
    pub lights: [[f32; 4]; LIGHTS],
    pub shapes: [[f32; 4]; BARS],
}

#[derive(Clone, Copy, Default)]
pub struct Bar {
    pub center: V,
    /// Unit vectors along the width, the thickness and the length.
    pub(crate) axes: [V; 3],
    /// Half sizes along them.
    pub(crate) half: V,
    speed: V,
    spin: V,
    /// The spin it returns to after a bump.
    calm_spin: V,
    fall: f64,
    /// Distance from the centre it leans to.
    far: f64,
    /// One over the mass, and over the inertia around each axis.
    light: f64,
    ease: V,
    /// How far it has taken shape, from 0 to 1, and the seconds that takes.
    pub seen: f64,
    rise: f64,
    /// It has a place in the world.
    pub here: bool,
}

#[derive(Clone)]
pub struct World {
    pub time: f64,
    pub bars: [Bar; BARS],
    /// Bumps so far.
    pub bumps: u32,
    /// The bars are in a ring that tells the hour.
    ring: bool,
    random: u32,
    /// The bars that become towers of the city. No new ones form then.
    pub(crate) keep: Option<[bool; BARS]>,
    /// How much of that change has gone by: the other bars rush past.
    pub(crate) rush: f64,
}

impl World {
    pub fn new(seed: u32, clock: bool) -> Self {
        let mut world = Self {
            time: 0.0,
            bars: Default::default(),
            bumps: 0,
            ring: clock,
            random: seed,
            keep: None,
            rush: 0.0,
        };
        for k in 0..BARS {
            if clock {
                world.place_in_ring(k);
            } else {
                let near = 3.0 + k as f64 * 1.6;
                world.place(k, near, near + 1.6, 3.0);
            }
            world.bars[k].seen = 1.0;
        }
        world
    }

    fn random(&mut self, from: f64, to: f64) -> f64 {
        self.random = self.random.wrapping_add(0x6D2B79F5);
        let mut x = (self.random ^ self.random >> 15).wrapping_mul(1 | self.random);
        x = x.wrapping_add((x ^ x >> 7).wrapping_mul(61 | x)) ^ x;
        from + (x ^ x >> 14) as f64 / 4294967296.0 * (to - from)
    }

    /// Puts a new bar where it touches no other, between two depths. If there is no room it
    /// waits for the next step.
    fn place(&mut self, k: usize, near: f64, far: f64, rise: f64) {
        self.bars[k].here = false;
        let half = [self.random(0.32, 0.54), self.random(0.22, 0.38), self.random(2.0, 3.3)];
        let mass = half[0] * half[1] * half[2] * 8.0;
        let [x, y, z] = half.map(|v| v * v);
        let mut bar = Bar {
            half,
            light: 1.0 / mass,
            ease: [3.0 / mass / (y + z), 3.0 / mass / (x + z), 3.0 / mass / (x + y)],
            fall: self.random(0.24, 0.44),
            far: self.random(3.2, 4.7),
            rise,
            here: true,
            ..Default::default()
        };
        for _ in 0..30 {
            let (sin, cos) = self.random(0.0, std::f64::consts::TAU).sin_cos();
            bar.center = [cos * bar.far * 1.25, sin * bar.far * 0.85, self.random(near, far)];
            let (side, tilt) = (self.random(0.0, std::f64::consts::TAU), self.random(0.5, 1.15));
            let along = [side.cos() * tilt.sin(), side.sin() * tilt.sin(), tilt.cos()];
            bar.point(along, self.random(0.0, 3.0));
            let wobble = unit([self.random(-1.0, 1.0), self.random(-1.0, 1.0), self.random(-1.0, 1.0)]);
            let roll = self.random(0.06, 0.12) * if self.random(0.0, 1.0) < 0.5 { -1.0 } else { 1.0 };
            bar.calm_spin = add(wobble.map(|v| v * 0.07), along, roll);
            bar.spin = bar.calm_spin;
            bar.speed = [0.0, 0.0, -bar.fall];
            if !self.bars.iter().any(|o| o.here && touch(o, &bar, 0.25).is_some()) {
                self.bars[k] = bar;
                return;
            }
        }
    }

    /// The hours stay still, with the quarters longer.
    fn place_in_ring(&mut self, k: usize) {
        let n = k as f64;
        let quarter = k.is_multiple_of(3);
        let (x, y) = (n / 12.0 * std::f64::consts::TAU).sin_cos();
        let y = -y;
        let far = if quarter { 3.7 } else { 4.0 };
        let side = if k % 2 == 1 { 1.0 } else { -1.0 };
        let bar = &mut self.bars[k];
        bar.center = [x * far, y * far, 8.7 + 0.35 * (self.time * 0.21 + n * 1.7).sin()];
        bar.half = [0.20, 0.20, if quarter { 1.30 } else { 0.90 }];
        // They never point ahead, so none of them turns over on the way.
        bar.point_from(
            [0.0, 0.0, 1.0],
            unit([x, y, 0.55 * (self.time * 0.11 + n * 0.8).sin()]),
            self.time * (0.09 + 0.004 * n) * side + n,
        );
        bar.rise = 2.5;
        bar.here = true;
    }

    /// Moves everything `seconds` forward.
    pub fn advance(&mut self, seconds: f64) {
        let steps = (seconds * 62.0).ceil().max(1.0);
        for _ in 0..steps as usize {
            self.step(seconds / steps);
        }
    }

    /// The same, but the bars only fall at a part of their `pace`.
    pub fn advance_slowly(&mut self, seconds: f64, pace: f64) {
        if self.ring {
            return self.advance(seconds);
        }
        let end = self.time + seconds;
        self.advance(seconds * pace);
        self.time = end;
    }

    fn step(&mut self, dt: f64) {
        self.time += dt;
        for bar in &mut self.bars {
            if bar.here {
                bar.seen = (bar.seen + dt / bar.rise).min(1.0);
            }
        }
        if self.ring {
            (0..BARS).for_each(|k| self.place_in_ring(k));
            return;
        }
        for k in 0..BARS {
            let bar = &mut self.bars[k];
            // It went past the viewer, where nothing of it shows any more.
            if !bar.here || bar.center[2] + bar.axes[2][2].abs() * bar.half[2] < 1.0 {
                if self.keep.is_some() {
                    bar.here = false;
                } else {
                    self.place(k, 23.0, 25.5, 11.0);
                }
            } else {
                match self.keep {
                    Some(keep) if keep[k] => bar.speed[2] *= 1.0 - (self.rush * 3.0).min(1.0) * dt,
                    Some(_) => bar.center[2] -= 9.0 * self.rush * dt,
                    None => {}
                }
                bar.drift(dt);
            }
        }
        // Each round undoes what the one before pushed into a third bar.
        for round in 0..4 {
            for i in 0..BARS {
                for j in i + 1..BARS {
                    let [a, b] = self.bars.get_disjoint_mut([i, j]).unwrap();
                    if a.here && b.here && bump(a, b) && round == 0 {
                        self.bumps += 1;
                    }
                }
            }
        }
    }

    /// What the shader needs. `hour` is only for the clock.
    pub fn moment(&self, hour: f64, fade: f64, size: (u32, u32)) -> Moment {
        let t = self.time;
        let camera = [
            0.22 * (t * 0.071).sin(),
            0.16 * (t * 0.053 + 1.0).sin(),
            0.020 * (t * 0.047).sin(),
            0.016 * (t * 0.061 + 2.0).sin(),
        ];
        let mut m = Moment {
            // The fog repeats after this time, because the shader has less precision.
            screen: [
                size.0 as f32,
                size.1 as f32,
                (t % 4000.0) as f32,
                ((t * 24.0).floor() % 240.0) as f32,
            ],
            camera: camera.map(|v| v as f32),
            fade: [fade as f32, 0.0, 0.0, 0.0],
            ..Default::default()
        };
        for (k, bar) in self.bars.iter().enumerate() {
            let hours_away = ((hour - k as f64 + 18.0).rem_euclid(12.0) - 6.0).abs();
            let lit = if self.ring { (1.0 - hours_away).max(0.0) } else { 0.0 };
            m.bars[k] = [
                four(bar.center, lit),
                four(bar.axes[0], bar.half[0]),
                four(bar.axes[1], bar.half[1]),
                four(bar.axes[2], bar.half[2]),
            ];
            let seen = if bar.here { ease(bar.seen) } else { 0.0 };
            m.shapes[k] = [seen as f32, dot(bar.half, bar.half) as f32, 0.0, 0.0];
        }
        for i in 0..LIGHTS {
            m.lights[i] = four(light(i, t), 0.65 + 0.35 * (t * 0.31 + i as f64 * 2.1).sin());
            for (j, point) in m.wakes[i].iter_mut().enumerate() {
                let n = j as f64;
                let p = light(i, t - n * 0.75);
                // The wake is left behind as we fall.
                let z = (p[2] - n * 0.16).max(1.0);
                *point = four(
                    [
                        (p[0] - camera[0]) / z - camera[2],
                        (p[1] - camera[1]) / z - camera[3],
                        z,
                    ],
                    0.050 / z * (1.0 - 0.7 * n / (TRAIL - 1) as f64),
                );
            }
        }
        m
    }
}

impl Bar {
    /// Points its length to `along` and turns it `roll` around it.
    fn point(&mut self, along: V, roll: f64) {
        let up = if along[1].abs() > 0.9 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        self.point_from(up, along, roll);
    }

    /// The same, with its thickness towards `up` before the roll.
    fn point_from(&mut self, up: V, along: V, roll: f64) {
        let side = unit(cross(up, along));
        self.axes = [side, cross(along, side), along];
        self.turn(along, roll);
    }

    /// Turns around `spin`, as far as its length times `dt`.
    fn turn(&mut self, spin: V, dt: f64) {
        let speed = dot(spin, spin).sqrt();
        if speed < 1e-7 {
            return;
        }
        let n = spin.map(|v| v / speed);
        let (sin, cos) = (speed * dt).sin_cos();
        let turned = |v: V| {
            let flat = add(v.map(|x| x * cos), cross(n, v), sin);
            add(flat, n, dot(n, v) * (1.0 - cos))
        };
        let along = unit(turned(self.axes[2]));
        let side = turned(self.axes[0]);
        let side = unit(add(side, along, -dot(side, along)));
        self.axes = [side, cross(along, side), along];
    }

    /// Each bar falls at its own pace and leans back to its distance from the centre, which
    /// stays clear.
    fn drift(&mut self, dt: f64) {
        let (x, y) = (self.center[0] / 1.25, self.center[1] / 0.85);
        let r = x.hypot(y).max(1e-6);
        let (x, y) = (x / r, y / r);
        let pull = (self.far - r) * if r < 2.9 { 0.16 } else { 0.07 };
        let goal = [x * pull - y * 0.05, y * pull + x * 0.05, -self.fall];
        self.speed = std::array::from_fn(|i| self.speed[i] + (goal[i] - self.speed[i]) * 0.22 * dt);
        self.spin = std::array::from_fn(|i| self.spin[i] + (self.calm_spin[i] - self.spin[i]) * 0.12 * dt);
        self.center = add(self.center, self.speed, dt);
        self.turn(self.spin, dt);
    }

    /// The spin that a push with this torque gives.
    fn spun(&self, torque: V) -> V {
        (0..3).fold([0.0; 3], |sum, i| {
            add(sum, self.axes[i], dot(torque, self.axes[i]) * self.ease[i])
        })
    }

    /// The point of the bar closest to `p`.
    fn closest(&self, p: V) -> V {
        let d = add(p, self.center, -1.0);
        (0..3).fold(self.center, |sum, i| {
            let along = dot(d, self.axes[i]).clamp(-self.half[i], self.half[i]);
            add(sum, self.axes[i], along)
        })
    }
}

/// When two bars are closer than `gap`: the direction from `a` to `b` in which they overlap
/// least, and how much.
pub(crate) fn touch(a: &Bar, b: &Bar, gap: f64) -> Option<(V, f64)> {
    let d = add(b.center, a.center, -1.0);
    let reach = dot(a.half, a.half).sqrt() + dot(b.half, b.half).sqrt() + gap;
    if dot(d, d) > reach * reach {
        return None;
    }
    // If they do not touch, one of these directions separates them.
    let faces = a.axes.into_iter().chain(b.axes).map(|n| (n, 1.0));
    let edges = a.axes.into_iter().flat_map(|x| b.axes.map(|y| cross(x, y)));
    let edges = edges.filter_map(|n| {
        let length = dot(n, n).sqrt();
        // A face wins a tie.
        (length > 0.05).then(|| (n.map(|v| v / length), 1.02))
    });
    let mut best = (f64::INFINITY, [0.0; 3], 0.0);
    for (n, cost) in faces.chain(edges) {
        let reach: f64 = (0..3)
            .map(|i| a.half[i] * dot(a.axes[i], n).abs() + b.half[i] * dot(b.axes[i], n).abs())
            .sum();
        let apart = dot(d, n);
        let deep = reach + gap - apart.abs();
        if deep <= 0.0 {
            return None;
        }
        if deep * cost < best.0 {
            best = (deep * cost, if apart < 0.0 { n.map(|v| -v) } else { n }, deep);
        }
    }
    Some((best.1, best.2))
}

/// Separates two bars that touch and makes them bounce. True when it is a bump one can see, and
/// not just leaning.
fn bump(a: &mut Bar, b: &mut Bar) -> bool {
    let Some((n, deep)) = touch(a, b, 0.015) else {
        return false;
    };
    // Going back and forth between them ends in a point that both share.
    let (mut p, mut q) = (a.center, b.center);
    for _ in 0..10 {
        p = b.closest(a.closest(p));
        q = a.closest(b.closest(q));
    }
    let point = add(p, q, 1.0).map(|v| v / 2.0);
    let (ra, rb) = (add(point, a.center, -1.0), add(point, b.center, -1.0));
    let speed = add(
        add(b.speed, cross(b.spin, rb), 1.0),
        add(a.speed, cross(a.spin, ra), 1.0),
        -1.0,
    );
    let into = dot(speed, n);
    if into < 0.0 {
        let bounce = if into < -0.03 { 1.7 } else { 1.0 };
        let hit = -bounce * into / give(a, b, ra, rb, n);
        push(a, b, ra, rb, n, hit);
        // A little friction.
        let slide = add(speed, n, -into);
        let length = dot(slide, slide).sqrt();
        if length > 1e-4 {
            let n = slide.map(|v| v / length);
            let stop = length / give(a, b, ra, rb, n);
            push(a, b, ra, rb, n, -stop.min(hit * 0.12));
        }
    }
    let share = deep / (a.light + b.light);
    a.center = add(a.center, n, -share * a.light);
    b.center = add(b.center, n, share * b.light);
    into < -0.05
}

/// How fast a push of 1 along `n` separates them.
fn give(a: &Bar, b: &Bar, ra: V, rb: V, n: V) -> f64 {
    let turning = |bar: &Bar, r: V| dot(n, cross(bar.spun(cross(r, n)), r));
    a.light + b.light + turning(a, ra) + turning(b, rb)
}

fn push(a: &mut Bar, b: &mut Bar, ra: V, rb: V, n: V, by: f64) {
    a.speed = add(a.speed, n, -by * a.light);
    b.speed = add(b.speed, n, by * b.light);
    a.spin = add(a.spin, a.spun(cross(ra, n)), -by);
    b.spin = add(b.spin, b.spun(cross(rb, n)), by);
}

pub(crate) fn light(i: usize, t: f64) -> V {
    let n = i as f64;
    let side = if i % 2 == 1 { -1.0 } else { 1.0 };
    let (sin, cos) = (t * (0.105 + 0.022 * n) * side + n * 2.4).sin_cos();
    let r = 1.9 + 0.9 * (t * 0.13 + n * 1.9).sin();
    [cos * r * 1.25, sin * r * 0.8, 8.2 + 4.2 * (t * 0.093 + n * 1.3).sin()]
}

pub fn ease(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// a + b · k
pub(crate) fn add(a: V, b: V, k: f64) -> V {
    std::array::from_fn(|i| a[i] + b[i] * k)
}

pub(crate) fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub(crate) fn unit(v: V) -> V {
    let length = dot(v, v).sqrt().max(1e-9);
    v.map(|x| x / length)
}

pub(crate) fn four(v: V, w: f64) -> [f32; 4] {
    [v[0] as f32, v[1] as f32, v[2] as f32, w as f32]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bars_never_go_through_each_other() {
        for seed in [7, 99, 12345] {
            let mut world = World::new(seed, false);
            for _ in 0..60 * 240 {
                world.advance(1.0 / 60.0);
                for i in 0..BARS {
                    let a = &world.bars[i];
                    assert!(a.center.iter().all(|v| v.is_finite()));
                    for b in &world.bars[i + 1..] {
                        let deep = touch(a, b, 0.0).map_or(0.0, |t| t.1);
                        assert!(!a.here || !b.here || deep < 0.001, "{deep} at {}", world.time);
                    }
                }
            }
            assert!(world.bumps > 8, "{}", world.bumps);
        }
    }

    #[test]
    fn bars_take_shape_little_by_little() {
        let mut world = World::new(7, false);
        let mut before = world.bars;
        let mut born = 0;
        for _ in 0..60 * 120 {
            world.advance(1.0 / 60.0);
            for (now, before) in world.bars.iter().zip(&before) {
                if now.seen < before.seen {
                    born += 1;
                    assert!(now.seen < 0.01 && now.center[2] > 22.0);
                } else {
                    assert!(now.seen - before.seen < 0.01);
                }
            }
            before = world.bars;
        }
        assert!(born > 5, "{born}");
    }

    #[test]
    fn the_clock_turns_evenly() {
        let mut world = World::new(1, true);
        for _ in 0..60 * 120 {
            let before = world.bars;
            world.advance(1.0 / 60.0);
            for (a, b) in world.bars.iter().zip(&before) {
                assert!((0..3).all(|i| dot(a.axes[i], b.axes[i]) > 0.9999));
            }
        }
    }

    #[test]
    fn the_bar_of_the_hour_shines() {
        let m = World::new(1, true).moment(16.25, 1.0, (1920, 1080));
        let lit: Vec<f32> = m.bars.iter().map(|b| b[0][3]).collect();
        assert_eq!(lit[4], 0.75);
        assert_eq!(lit[5], 0.25);
        assert_eq!(lit.iter().sum::<f32>(), 1.0);
        let drifting = World::new(1, false).moment(16.25, 1.0, (1920, 1080));
        assert!(drifting.bars.iter().all(|b| b[0][3] == 0.0));
    }
}
