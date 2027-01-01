//! Deriva turns into the city: its bars fall and become towers. Where each one lands is worked out
//! beforehand, so that none goes through another on the way.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use super::morph::{CELLS, Camera, Ground, LONG, Moment, Tower, hash, index, mix, mix3, part, screen, width};
use crate::drift::world::{self, BARS, Bar, LIGHTS, TRAIL, V, World, add, cross, dot, ease, four, unit};

const STEP: f64 = 1.0 / 60.0;
/// Seconds between asking for a plan and the change.
pub const LEAD: f64 = 3.0;
/// The bars stop mattering after this part of the change.
const LAST: f64 = 0.9;

/// Where a bar lands, and how.
#[derive(Clone, Copy)]
struct Goal {
    tower: Tower,
    /// When it leaves its way and when it lands, as parts of the change.
    leave: f64,
    land: f64,
    /// How it stands there.
    axes: [V; 3],
    /// It stands with its width across.
    across: bool,
}

/// The line of a street that a light joins.
struct Street {
    x: f64,
    dir: f64,
    rate: f64,
    from: f64,
}

pub struct Fall {
    /// Time of Deriva and of the city when the change begins.
    start: f64,
    city: f64,
    /// The bars on their own, from `LEAD` seconds before.
    frames: Arc<Vec<[Bar; BARS]>>,
    goals: [Option<Goal>; BARS],
    streets: Vec<Street>,
    /// When each cell comes out of the ground.
    rise: Vec<f64>,
    /// Shine of the bar of the hour, and how far each bar was from the plan. Both fade away.
    lit: [f64; BARS],
    off: [V; BARS],
}

impl Fall {
    /// Works out the change that begins `LEAD` seconds after `world`. `cities` are the moments of the
    /// city to try. None when the bars do not fit well in any of them within the `limit`.
    pub fn plan(mut world: World, cities: &[f64], limit: Duration, strict: bool) -> Option<Self> {
        let began = Instant::now();
        let start = world.time + LEAD;
        let count = ((LEAD + LONG * LAST) / STEP) as usize;
        let mut frames = Vec::with_capacity(count + 1);
        for i in 0..=count {
            let u = (i as f64 * STEP - LEAD) / LONG;
            if u > -1e-9 {
                world
                    .keep
                    .get_or_insert_with(|| world.bars.map(|b| b.here && b.seen > 0.25 && b.center[2] > 4.2));
                world.rush = u.max(0.0);
            }
            frames.push(world.bars);
            world.advance(STEP);
        }
        let falling: Vec<usize> = (0..BARS).filter(|&k| world.keep.is_some_and(|keep| keep[k])).collect();
        if strict && falling.len() < 6 {
            return None;
        }
        let frames = Arc::new(frames);
        let mut best: Option<(f64, Self)> = None;
        for &city in cities {
            let mut fall = Self {
                start,
                city,
                frames: frames.clone(),
                goals: [None; BARS],
                streets: vec![],
                rise: vec![],
                lit: [0.0; BARS],
                off: [[0.0; 3]; BARS],
            };
            fall.choose(&falling);
            let touching = fall.touching();
            if best.as_ref().is_none_or(|(least, _)| touching < *least) {
                best = Some((touching, fall));
            }
            if touching < 0.01 || began.elapsed() > limit {
                break;
            }
        }
        let (touching, mut fall) = best?;
        if strict && touching > 0.04 {
            return None;
        }
        fall.find_streets();
        fall.find_rise();
        Some(fall)
    }

    /// The plan is for these bars, which `world` has reached by itself. False when they ended up
    /// somewhere else.
    pub fn meets(&mut self, world: &World, hour: f64) -> bool {
        let shine = world.moment(hour, 1.0, (1, 1));
        for (k, real) in world.bars.iter().enumerate() {
            let planned = self.free(k, (world.time - self.start) / LONG);
            if real.half != planned.half || real.here != planned.here {
                return false;
            }
            self.off[k] = add(real.center, planned.center, -1.0);
            self.lit[k] = shine.bars[k][0][3] as f64;
        }
        self.off.iter().all(|v| dot(*v, *v) < 0.1)
    }

    /// The moment of the city when the change ends.
    pub fn end(&self) -> f64 {
        self.city + LONG
    }

    /// Bar `k` as it would go without the city.
    fn free(&self, k: usize, u: f64) -> Bar {
        let last = self.frames.len() - 1;
        let at = ((u * LONG + LEAD) / STEP).clamp(0.0, last as f64 - 0.001);
        let (i, f) = (at as usize, at.fract());
        let (a, b) = (&self.frames[i][k], &self.frames[i + 1][k]);
        let mut bar = *a;
        if a.half == b.half && a.here && b.here {
            bar.center = mix3(a.center, b.center, f);
            bar.axes = std::array::from_fn(|n| unit(mix3(a.axes[n], b.axes[n], f)));
            bar.seen = mix(a.seen, b.seen, f);
        }
        bar.center = add(bar.center, self.off[k], 1.0 - part(u, 0.0, 0.11));
        bar
    }

    /// Where bar `k` is in the city on its way to its goal.
    fn pose(&self, k: usize, goal: &Goal, u: f64, camera: &Camera) -> Bar {
        let free = self.free(k, u);
        let mut bar = free;
        bar.center = camera.to_city(free.center);
        bar.axes = right_handed(free.axes.map(|v| camera.turned(v)));
        if u <= goal.leave {
            return bar;
        }
        let tower = &goal.tower;
        let long = free.half[2];
        let s = part(u, goal.leave, goal.land - 0.03);
        let drop = ((u - goal.land + 0.075) / 0.075).clamp(0.0, 1.0);
        // It sticks out more than its tower at first, and then settles.
        let top = tower.top + 1.5 * (1.0 - part(u, goal.land + 0.02, goal.land + 0.16));
        let over = [tower.x(), mix(long + 0.5, top - long, drop * drop), tower.z()];
        let wide = if goal.across {
            [tower.half[1], tower.half[0]]
        } else {
            tower.half
        };
        // It arrives from above, so it does not sweep through what already stands.
        let beside = part(u, goal.leave, goal.land - 0.07);
        bar.center = [
            mix(bar.center[0], over[0], beside),
            mix(bar.center[1], over[1], s),
            mix(bar.center[2], over[2], beside),
        ];
        bar.axes = swing(bar.axes, goal.axes, part(u, goal.leave, goal.land - 0.08));
        bar.half = [mix(free.half[0], wide[0], s), mix(free.half[1], wide[1], s), long];
        bar
    }

    /// Gives each bar its tower: the order with the least touching on the way.
    fn choose(&mut self, falling: &[usize]) {
        let mut sites = sites(self.city + LONG);
        sites.sort_by(|a, b| a.z().total_cmp(&b.z()));
        let last = sites.len().saturating_sub(1).max(1) as f64;
        let goal = |k: usize, i: usize| {
            let land = 0.54 + 0.20 * i as f64 / last;
            let leave = land - 0.42;
            let camera = Camera::new(self.city + leave * LONG, leave, 0.0);
            let (axes, across) = stand(right_handed(self.free(k, leave).axes.map(|v| camera.turned(v))));
            Goal {
                tower: sites[i],
                leave,
                land,
                axes,
                across,
            }
        };
        let times: Vec<(f64, Camera)> = (0..32)
            .map(|n| 0.12 + 0.02 * n as f64)
            .map(|u| (u, Camera::new(self.city + u * LONG, u, 0.0)))
            .collect();
        let mut falling = falling.to_vec();
        falling.sort_by(|&a, &b| self.free(a, 0.1).center[2].total_cmp(&self.free(b, 0.1).center[2]));
        let used = falling.len().min(sites.len());
        let goals: Vec<Vec<Goal>> = (0..used)
            .map(|n| (0..used).map(|i| goal(falling[n], i)).collect())
            .collect();
        let paths: Vec<Vec<Vec<Bar>>> = goals
            .iter()
            .enumerate()
            .map(|(n, goals)| {
                let path = |goal| times.iter().map(|(u, c)| self.pose(falling[n], goal, *u, c)).collect();
                goals.iter().map(path).collect()
            })
            .collect();
        let cost = |order: &[usize]| {
            let mut sum = 0.0;
            for (n, &i) in order.iter().enumerate() {
                let a = &paths[n][i];
                let way = add(a[0].center, a[a.len() - 1].center, -1.0);
                sum += 0.03 * way[0].hypot(way[2]);
                for (m, &j) in order.iter().enumerate().skip(n + 1) {
                    let touches = a.iter().zip(&paths[m][j]);
                    sum += touches
                        .filter_map(|(a, b)| world::touch(a, b, 0.05))
                        .map(|t| t.1)
                        .sum::<f64>();
                }
            }
            sum
        };
        let mut order: Vec<usize> = (0..used).collect();
        let mut least = cost(&order);
        let mut random = self.city.to_bits() as u32 | 1;
        let mut next = |below: usize| {
            random = random.wrapping_mul(1103515245).wrapping_add(12345);
            (random >> 8) as usize % below
        };
        for _ in 0..if used > 1 { 260 } else { 0 } {
            let (i, j) = (next(used), next(used));
            order.swap(i, j);
            let now = if i == j { least } else { cost(&order) };
            if now <= least {
                least = now;
            } else {
                order.swap(i, j);
            }
        }
        for (n, &i) in order.iter().enumerate() {
            self.goals[falling[n]] = Some(goals[n][i]);
        }
    }

    /// The bars `u` of the way, in the city, and how much they show.
    fn bars(&self, u: f64, camera: &Camera) -> [(Bar, f64); BARS] {
        std::array::from_fn(|k| match &self.goals[k] {
            Some(goal) => {
                let bar = self.pose(k, goal, u, camera);
                (bar, 1.0 - part(u, goal.land + 0.10, goal.land + 0.21))
            }
            None => {
                let mut bar = self.free(k, u);
                let seen = if bar.here { ease(bar.seen) } else { 0.0 };
                bar.center = camera.to_city(bar.center);
                bar.axes = bar.axes.map(|v| camera.turned(v));
                (bar, seen * (1.0 - part(u, 0.20, 0.42)))
            }
        })
    }

    /// How deep two bars go into each other at worst.
    fn touching(&self) -> f64 {
        let mut worst = 0.0f64;
        for n in 0..(LONG * 30.0) as usize {
            let u = n as f64 / (LONG * 30.0);
            let bars = self.bars(u, &Camera::new(self.city + u * LONG, u, 0.0));
            for (i, (a, seen)) in bars.iter().enumerate() {
                for (b, other) in &bars[i + 1..] {
                    if seen.min(*other) > 0.08
                        && let Some((_, deep)) = world::touch(a, b, 0.0)
                    {
                        worst = worst.max(deep);
                    }
                }
            }
        }
        worst
    }

    /// Each light joins a light of the streets, which runs along the same line.
    fn find_streets(&mut self) {
        let middle = self.city + 0.62 * LONG;
        for x in [1.0, 0.0, 2.0, -1.0, 3.0, -2.0, 4.0, -3.0, 5.0, -4.0, 6.0, -5.0] {
            // As `run` does in city.hlsl.
            let n = hash(x, 4.0);
            if n < 0.34 || self.streets.len() == LIGHTS {
                continue;
            }
            let dir = if n > 0.67 { 1.0 } else { -1.0 };
            let rate = 0.03 + 0.04 * n;
            let ahead = middle * super::morph::SPEED + 9.0;
            let turn = (ahead / 20.0 * dir + n * 31.0 - middle * rate - 0.985).round();
            self.streets.push(Street {
                x,
                dir,
                rate,
                from: turn + 0.985 - n * 31.0,
            });
        }
    }

    /// When each cell comes out of the ground: a wave from every landing.
    fn find_rise(&mut self) {
        let here = ((self.city + LONG) * super::morph::SPEED).floor() as i64;
        self.rise = vec![0.0; CELLS * CELLS];
        for z in here - 20..here - 20 + CELLS as i64 {
            for x in -(CELLS as i64) / 2..CELLS as i64 / 2 {
                let (cx, cz) = (x as f64 + 0.5, z as f64 + 0.5);
                let wave = |g: &Goal| g.land + 0.012 + 0.021 * (g.tower.x() - cx).hypot(g.tower.z() - cz);
                let first = self.goals.iter().flatten().map(wave).fold(0.75, f64::min);
                self.rise[index(x, z)] = first + 0.05 * hash(x as f64 + 0.3, z as f64 + 0.9);
            }
        }
    }

    fn light(&self, i: usize, u: f64, ago: f64, camera: &Camera) -> V {
        let t = self.start + u * LONG - ago;
        let before = u - ago / LONG;
        let p = world::light(i, t);
        let mut old = p;
        // The wake is left behind as we fall.
        old[2] = (old[2] - ago / 0.75 * 0.16).max(1.0);
        let Some(street) = self.streets.get(i % self.streets.len().max(1)) else {
            return old;
        };
        if u <= 0.0 {
            return old;
        }
        // Where it was then, seen from here now.
        let city = self.city + before * LONG;
        let way = [street.x, 0.02, (street.from + city * street.rate) * 20.0 * street.dir];
        let join = part(before, 0.16 + 0.03 * i as f64, 0.56 + 0.03 * i as f64);
        let real = mix3(Camera::new(city, before.max(0.0), 0.0).to_city(p), way, join);
        mix3(old, camera.to_eye(real), part(u, 0.10, 0.30))
    }

    /// What the shader needs `u` of the way.
    pub fn moment(&self, u: f64, night: f64, size: (u32, u32), ground: &mut Ground) -> Moment {
        let (t, city) = (self.start + u * LONG, self.city + u * LONG);
        let camera = Camera::new(city, u, 0.0);
        let calm = 1.0 - part(u, 0.0, 0.6);
        let sway = [
            0.22 * (t * 0.071).sin(),
            0.16 * (t * 0.053 + 1.0).sin(),
            0.020 * (t * 0.047).sin(),
            0.016 * (t * 0.061 + 2.0).sin(),
        ]
        .map(|v| v * calm);
        let mut m = Moment {
            view: camera.rows(),
            look: [
                width(size, part(u, 0.05, 0.85)),
                (1.0 - part(u, 0.05, 0.72)).powi(3) * 0.22,
                part(u, 0.22, 0.70),
                match u {
                    u if u >= 1.0 => 1.0,
                    u if u > 0.02 => part(u, 0.2, 0.9).clamp(0.0001, 0.999),
                    _ => 0.0,
                },
            ]
            .map(|v| v as f32),
            ..Default::default()
        };
        m.view[0][3] = (t % 4000.0) as f32;
        m.base.screen = screen(size, city);
        m.base.camera = sway.map(|v| v as f32);
        m.base.fade = [1.0, night as f32, 0.0, 0.0];

        let mut standing = [0.0; BARS];
        for k in 0..BARS {
            let mut bar = self.free(k, u);
            let mut seen = if bar.here { ease(bar.seen) } else { 0.0 };
            let mut lit = self.lit[k] * (1.0 - part(u, 0.0, 0.15));
            let mut cover = 0.0;
            if let Some(goal) = &self.goals[k] {
                let (land, age) = (goal.land, (u - goal.land) * LONG);
                if u > goal.leave {
                    bar = self.pose(k, goal, u, &camera);
                    bar.center = camera.to_eye(bar.center);
                    bar.axes = bar.axes.map(|v| camera.axes.map(|a| dot(a, v)));
                    cover = part(u, goal.leave + 0.10, land);
                    standing[k] = part(u, land + 0.10, land + 0.21);
                    lit += if age < 0.0 {
                        0.35 * part(u, land - 0.2, land)
                    } else {
                        (0.35 + 0.65 * ease(age / 0.12)) * (-age * 1.1).exp()
                    };
                    seen = mix(seen, 1.0, part(u, goal.leave, goal.leave + 0.25));
                }
                let tower = &goal.tower;
                let from = camera.row();
                m.landings[k] = [tower.x(), tower.z() - from, age, 0.0].map(|v| v as f32);
            } else {
                m.landings[k] = [0.0, 0.0, -1.0, 0.0];
                seen *= 1.0 - part(u, 0.20, 0.42);
            }
            m.base.bars[k] = [
                four(bar.center, lit),
                four(bar.axes[0], bar.half[0]),
                four(bar.axes[1], bar.half[1]),
                four(bar.axes[2], bar.half[2]),
            ];
            let seen = if standing[k] >= 1.0 { 0.0 } else { seen };
            m.base.shapes[k] = [seen as f32, dot(bar.half, bar.half) as f32, 0.0, 0.0];
            m.towers[k] = [cover as f32, standing[k] as f32, 0.0, 0.0];
        }
        for i in 0..LIGHTS {
            let n = i as f64;
            let on = 0.65 + 0.35 * (t * 0.31 + n * 2.1).sin();
            let on = on * (1.0 - part(u, 0.66 + 0.02 * n, 0.80 + 0.02 * n));
            m.base.lights[i] = four(self.light(i, u, 0.0, &camera), on);
            for (j, point) in m.base.wakes[i].iter_mut().enumerate() {
                let p = self.light(i, u, j as f64 * mix(0.75, 0.14, part(u, 0.1, 0.5)), &camera);
                let z = p[2].max(1.0);
                let wide = if p[2] < 1.0 { 0.0 } else { 0.050 / z };
                *point = four(
                    [(p[0] - sway[0]) / z - sway[2], (p[1] - sway[1]) / z - sway[3], z],
                    wide * (1.0 - 0.7 * j as f64 / (TRAIL - 1) as f64),
                );
            }
        }
        for (cell, rise) in ground.iter_mut().zip(&self.rise) {
            let x = ((u - rise) / 0.19).clamp(0.0, 1.0) - 1.0;
            *cell = [ease(1.0 + x * x * x) as f32, 1.0];
        }
        for (goal, standing) in self.goals.iter().zip(standing) {
            if let Some(goal) = goal {
                ground[index(goal.tower.cell.0, goal.tower.cell.1)] = [1.0, standing as f32];
            }
        }
        m
    }
}

/// Towers ahead of where the flight ends, well apart.
fn sites(t: f64) -> Vec<Tower> {
    let first = (t * super::morph::SPEED).floor() as i64;
    let mut all: Vec<(f64, Tower)> = (-8..=8)
        .flat_map(|x| (first + 5..first + 16).map(move |z| (x, z)))
        .filter_map(|(x, z)| {
            let (tower, far) = (Tower::at(x, z), (z - first) as f64);
            let good = tower.plain && tower.top > 0.45 && (x as f64 - 0.5).abs() < far * 0.56;
            good.then(|| (tower.top.min(2.4) - far * 0.08, tower))
        })
        .collect();
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut out: Vec<Tower> = vec![];
    for apart in [2.3, 1.6, 1.1] {
        for (_, tower) in &all {
            let near = |o: &Tower| (o.x() - tower.x()).hypot(o.z() - tower.z()) < apart;
            if out.len() < BARS && !out.iter().any(near) {
                out.push(*tower);
            }
        }
    }
    out
}

fn right_handed(axes: [V; 3]) -> [V; 3] {
    let [x, y, z] = axes;
    if dot(cross(x, y), z) < 0.0 {
        [x.map(|v| -v), y, z]
    } else {
        axes
    }
}

/// Turns the axes `a` towards `b`, `k` of the way, along the shortest path.
pub fn swing(a: [V; 3], b: [V; 3], k: f64) -> [V; 3] {
    let r = |i: usize, j: usize| (0..3).map(|n| b[n][i] * a[n][j]).sum::<f64>();
    let angle = ((r(0, 0) + r(1, 1) + r(2, 2) - 1.0) / 2.0).clamp(-1.0, 1.0).acos();
    if angle < 1e-5 {
        return a;
    }
    let n = unit([r(2, 1) - r(1, 2), r(0, 2) - r(2, 0), r(1, 0) - r(0, 1)]);
    let (sin, cos) = (angle * k).sin_cos();
    a.map(|v| {
        let flat = add(v.map(|x| x * cos), cross(n, v), sin);
        add(flat, n, dot(n, v) * (1.0 - cos))
    })
}

/// The way of standing up that asks a bar for the least turning, and if its width lies across. A box
/// looks the same from both ends.
fn stand(axes: [V; 3]) -> ([V; 3], bool) {
    let mut best = (f64::NEG_INFINITY, axes, false);
    for up in [[0.0, 1.0, 0.0], [0.0, -1.0, 0.0]] {
        for side in [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0]] {
            let way = [side, cross(up, side), up];
            let like = (0..3).map(|i| dot(way[i], axes[i])).sum::<f64>();
            if like > best.0 {
                best = (like, way, side[0] == 0.0);
            }
        }
    }
    (best.1, best.2)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (u32, u32) = (2560, 1440);

    fn cities(seed: u64) -> Vec<f64> {
        (0..12).map(|i| 60.0 + (seed * 971 + i * 277) as f64 % 3000.0).collect()
    }

    #[test]
    fn bars_reach_the_city_without_going_through_each_other() {
        let mut planned = 0;
        for seed in 0..12 {
            let mut world = World::new(seed as u32 * 77 + 5, seed == 3);
            world.advance(seed as f64 * 30.0);
            let began = Instant::now();
            let fall = Fall::plan(world.clone(), &cities(seed), Duration::from_secs(20), true);
            let took = began.elapsed();
            let Some(mut fall) = fall else {
                println!("{seed}: none, {took:?}");
                continue;
            };
            let deep = fall.touching();
            println!(
                "{seed}: {} bars, {deep:.3} deep, {took:?}",
                fall.goals.iter().flatten().count()
            );
            assert!(deep <= 0.04);
            planned += 1;

            // The world goes on by itself meanwhile, at another rate.
            while world.time < fall.start {
                world.advance(1.0 / 144.0);
            }
            assert!(fall.meets(&world, 4.5));
            let mut ground = [[0.0; 2]; CELLS * CELLS];
            let u = (world.time - fall.start) / LONG;
            let (now, before) = (fall.moment(u, 0.0, SIZE, &mut ground), world.moment(4.5, 1.0, SIZE));
            let same = |a: &[f32; 4], b: &[f32; 4]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.02);
            for k in 0..BARS {
                assert!(same(&now.base.shapes[k], &before.shapes[k]));
                for n in 0..4 {
                    let (a, b) = (&now.base.bars[k][n], &before.bars[k][n]);
                    assert!(same(a, b) || before.shapes[k][0] == 0.0, "{a:?} {b:?}");
                }
            }
            for i in 0..LIGHTS {
                assert!(same(&now.base.lights[i], &before.lights[i]));
                for j in 0..TRAIL {
                    assert!(same(&now.base.wakes[i][j], &before.wakes[i][j]));
                }
            }
            let end = fall.moment(1.0, 0.0, SIZE, &mut ground);
            assert!(ground.iter().all(|g| *g == [1.0, 1.0]));
            assert_eq!(end.look[1..], [0.0, 1.0, 1.0]);
        }
        assert!(planned > 8, "{planned}");
    }
}
