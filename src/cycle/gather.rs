//! The tunnel turns into Deriva: its silk melts until only the twelve threads of light are left, and
//! each thread gathers into a bar of glass. Which bar takes which thread, and by which way, is worked
//! out beforehand, so that none goes through another.

use std::f64::consts::{PI, TAU};

use super::{
    fall::swing,
    morph::{LONG, mix, mix3, part},
};
use crate::{
    drift::world::{self, BARS, Bar, V, World, dot, unit},
    tunnel::{self, Tunnel},
};

const STEP: f64 = 1.0 / 60.0;
const THREADS: usize = 12;
/// Distance from the middle to the threads, and the rod that each one is at first: half its width, and
/// where it begins, which is out of view, and ends.
const ROUND: f64 = 4.0;
const THIN: f64 = 0.03;
const NEAR: f64 = 3.0;
const FAR: f64 = 35.0;
/// The bars are still rods until this part of the change.
const RODS: f64 = 0.46;

/// How a bar goes from its thread to its place. The times are parts of the change.
#[derive(Clone, Copy, Debug)]
struct Way {
    wait: f64,
    long: f64,
    /// How far it goes round on the way: away from the middle, ahead, and around it.
    out: f64,
    deep: f64,
    side: f64,
}

pub struct Gather {
    /// Time of the tunnel when the change begins.
    start: f64,
    /// Time of Deriva at that moment.
    time: f64,
    /// The bars on their own while it lasts, and the world that they leave at the end.
    frames: Vec<[Bar; BARS]>,
    end: World,
    /// The thread of each bar, and its way from it.
    ways: [Option<(usize, Way)>; BARS],
    /// How deep two bars go into each other at worst, added up.
    touching: f64,
}

impl Gather {
    /// Works out the change into `world`, which begins when the tunnel is at `start`.
    pub fn plan(mut world: World, start: f64) -> Self {
        let time = world.time;
        let count = (LONG / STEP).round() as usize;
        let mut frames = Vec::with_capacity(count + 1);
        for i in 0..count {
            frames.push(world.bars);
            // They start to fall once they are bars.
            world.advance_slowly(STEP, part(i as f64 / count as f64, 0.5, 1.0));
        }
        frames.push(world.bars);
        let mut gather = Self {
            start,
            time,
            frames,
            end: world,
            ways: [None; BARS],
            touching: f64::INFINITY,
        };
        gather.choose();
        gather
    }

    /// The tunnel is there already, maybe a little after the time of the plan.
    pub fn begin(&mut self, tunnel: &Tunnel) {
        self.start = tunnel.time;
    }

    /// Deriva as it is when the change ends.
    pub fn end(self) -> World {
        self.end
    }

    /// Bar `k` as it would be without the tunnel.
    fn free(&self, k: usize, u: f64) -> Bar {
        let last = self.frames.len() - 1;
        let at = (u * LONG / STEP).clamp(0.0, last as f64);
        let (i, f) = (at as usize, at.fract());
        let (a, b) = (&self.frames[i][k], &self.frames[(i + 1).min(last)][k]);
        let mut bar = *a;
        if f > 0.0 && a.half == b.half && a.here && b.here {
            bar.center = mix3(a.center, b.center, f);
            bar.axes = std::array::from_fn(|n| unit(mix3(a.axes[n], b.axes[n], f)));
            bar.seen = mix(a.seen, b.seen, f);
        }
        bar
    }

    /// The angle of a thread, from straight down.
    fn angle(&self, thread: usize, u: f64) -> f64 {
        thread as f64 / THREADS as f64 * TAU - Tunnel::turn(self.start + u * LONG)
    }

    /// Bar `k` on its way from its thread, and how far it has come.
    fn pose(&self, k: usize, thread: usize, way: &Way, u: f64) -> (Bar, f64) {
        let mut bar = self.free(k, u);
        // It gets shorter before it turns, so that its ends do not sweep the screen.
        let begin = RODS + way.wait;
        let short = part(u, begin, begin + 0.24);
        let gather = part(u, begin, begin + 0.34);
        let moved = part(u, begin + 0.08, begin + 0.08 + way.long);
        if moved >= 1.0 && gather >= 1.0 {
            return (bar, 1.0);
        }
        let angle = self.angle(thread, u);
        // The way round is chosen once, for where it arrives, so that it never changes its mind.
        let arrive = (begin + 0.08 + way.long).min(1.0);
        let (ends, quarter) = way_round(self.free(k, arrive).axes, self.angle(thread, arrive));
        let goal = if ends { other_end(bar.axes) } else { bar.axes };
        let start = rod(angle, quarter);
        // Its near end comes into view at an even pace.
        let (middle, long) = (bar.center[2], self.frames[0][k].half[2]);
        let near = 1.0 / mix(1.0 / NEAR, 1.0 / (middle - long).max(NEAR), short);
        let end = mix(FAR, (middle + long).max(near + long), short);
        let arc = (PI * moved).sin();
        let (sin, cos) = (angle + way.side * arc).sin_cos();
        let far = ROUND + way.out * arc;
        bar.center = [
            mix(-sin * far, bar.center[0], moved),
            mix(cos * far, bar.center[1], moved),
            mix((near + end) / 2.0, middle, short) + way.deep * arc,
        ];
        bar.axes = swing(start, goal, moved);
        bar.half = [
            mix(THIN, bar.half[0], gather),
            mix(THIN, bar.half[1], gather),
            mix((end - near) / 2.0, long, short),
        ];
        (bar, moved)
    }

    /// Gives each bar a thread near its angle, and looks for ways on which they do not touch.
    fn choose(&mut self) {
        let round = |k: usize| (-self.frames[0][k].center[0]).atan2(self.frames[0][k].center[1]);
        // Those that will soon leave do not come from a thread.
        let mut bars: Vec<usize> = (0..BARS)
            .filter(|&k| {
                let bar = &self.frames[0][k];
                let tail = bar.center[2] + bar.axes[2][2].abs() * bar.half[2];
                bar.here && tail - LONG * 0.55 > 1.0
            })
            .collect();
        bars.sort_by(|&a, &b| round(a).total_cmp(&round(b)));
        // In order, so that they do not cross: the cheapest choice that leaves some threads free.
        let gap = |k: usize, thread: usize| {
            let d = (round(k) - self.angle(thread, RODS) + PI).rem_euclid(TAU) - PI;
            d * d
        };
        let n = bars.len();
        let mut best = (f64::INFINITY, vec![]);
        for shift in 0..THREADS {
            let mut cost = vec![[f64::INFINITY; THREADS + 1]; n + 1];
            let mut taken = vec![[false; THREADS + 1]; n + 1];
            cost[0] = [0.0; THREADS + 1];
            for i in 1..=n {
                for j in i..=THREADS {
                    let take = cost[i - 1][j - 1] + gap(bars[i - 1], (j - 1 + shift) % THREADS);
                    taken[i][j] = take < cost[i][j - 1];
                    cost[i][j] = take.min(cost[i][j - 1]);
                }
            }
            if cost[n][THREADS] < best.0 {
                let (mut i, mut threads) = (n, vec![]);
                for j in (1..=THREADS).rev() {
                    if i > 0 && taken[i][j] {
                        threads.push((bars[i - 1], (j - 1 + shift) % THREADS));
                        i -= 1;
                    }
                }
                best = (cost[n][THREADS], threads);
            }
        }
        let pairs = best.1;

        let times: Vec<f64> = (0..50).map(|i| RODS + 0.05 + 0.01 * i as f64).collect();
        let path = |n: usize, way: &Way| -> Vec<Bar> {
            let (k, thread) = pairs[n];
            times.iter().map(|&u| self.pose(k, thread, way, u).0).collect()
        };
        let mut seed = self.start.to_bits() as u32 ^ (self.start.to_bits() >> 32) as u32;
        let mut next = |from: f64, to: f64| {
            seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
            from + (seed >> 8) as f64 / (1 << 24) as f64 * (to - from)
        };
        let touches = |n: usize, path: &[Bar], paths: &[Vec<Bar>]| -> f64 {
            let others = paths.iter().enumerate().filter(|(m, _)| *m != n);
            others
                .flat_map(|(_, other)| path.iter().zip(other))
                .filter_map(|(a, b)| world::touch(a, b, 0.06))
                .map(|t| t.1)
                .sum()
        };
        let detour = |w: &Way| 0.02 * (w.out.abs() + 0.4 * w.deep.abs());
        let mut best: (f64, Vec<Way>) = (f64::INFINITY, vec![]);
        for round in 0..40 {
            let mut ways: Vec<Way> = (0..pairs.len())
                .map(|n| {
                    if round > 3 && next(0.0, 1.0) < 0.75 {
                        return best.1[n];
                    }
                    Way {
                        wait: next(0.02, 0.10),
                        long: 0.36,
                        out: 0.0,
                        deep: 0.0,
                        side: 0.0,
                    }
                })
                .collect();
            let mut paths: Vec<_> = ways.iter().enumerate().map(|(n, w)| path(n, w)).collect();
            for _ in 0..60 {
                // Always the one that touches most.
                let worst = (0..paths.len())
                    .map(|n| (touches(n, &paths[n], &paths) * next(0.6, 1.0), n))
                    .max_by(|a, b| a.0.total_cmp(&b.0));
                let Some((_, n)) = worst.filter(|w| w.0 > 0.0) else {
                    break;
                };
                let mut least = touches(n, &paths[n], &paths) + detour(&ways[n]);
                for _ in 0..14 {
                    let wait = next(0.0, 0.11);
                    let way = Way {
                        wait,
                        long: next(0.32, 0.46 - wait),
                        out: next(-1.8, 2.2),
                        deep: next(-4.5, 4.5),
                        side: next(-0.5, 0.5),
                    };
                    let other = path(n, &way);
                    let cost = touches(n, &other, &paths) + detour(&way);
                    if cost < least {
                        least = cost;
                        ways[n] = way;
                        paths[n] = other;
                    }
                }
            }
            let sum: f64 = (0..paths.len()).map(|n| touches(n, &paths[n], &paths)).sum();
            if sum < best.0 {
                best = (sum, ways);
            }
            if best.0 < 0.01 {
                break;
            }
        }
        let mut chosen = [None; BARS];
        for ((k, thread), way) in pairs.iter().zip(best.1) {
            chosen[*k] = Some((*thread, way));
        }
        self.ways = chosen;
        self.touching = best.0;
    }

    /// What the shaders need `u` of the way: the tunnel, Deriva, and how much Deriva shows.
    pub fn moment(&self, u: f64, hour: f64, size: (u32, u32)) -> (tunnel::Moment, world::Moment, f64) {
        let tunnel = Tunnel {
            time: self.start + u * LONG,
        };
        let mut before = tunnel.moment(1.0, size);
        let silk = 1.0 - part(u, 0.02, 0.38);
        let bent = (1.0 - part(u, 0.04, 0.40)) as f32;
        before.look[1] = silk as f32;
        before.look[2] = bent;
        before.way[0] = before.way[0].map(|v| v * bent);
        before.way[1][3] *= silk as f32;

        let mut world = self.end.clone();
        world.time = self.time + u * LONG;
        let mut glow = [0.0; BARS];
        let mut seen = [part(u, 0.80, 1.0); BARS];
        for k in 0..BARS {
            world.bars[k] = self.free(k, u);
            if let Some((thread, way)) = &self.ways[k] {
                let (bar, moved) = self.pose(k, *thread, way, u);
                world.bars[k] = bar;
                // A thread shows whole, even if its bar is still taking shape.
                world.bars[k].seen = mix(1.0, bar.seen, moved);
                glow[k] = 0.55 * (1.0 - part(u, RODS + 0.14 + way.wait, RODS + 0.38 + way.wait));
                seen[k] = 1.0;
            }
        }
        let mut after = world.moment(hour, 1.0, size);
        for k in 0..BARS {
            after.bars[k][0][3] += glow[k] as f32;
            after.shapes[k][0] *= seen[k] as f32;
        }
        after.fade[1] = (1.0 - part(u, 0.47, 0.66)) as f32;
        for light in &mut after.lights {
            light[3] *= part(u, 0.55, 0.95) as f32;
        }
        // Both look from the same place.
        let k = part(u, 0.04, 0.40) as f32;
        let camera = std::array::from_fn(|i| before.camera[i] + (after.camera[i] - before.camera[i]) * k);
        before.camera = camera;
        after.camera = camera;
        (before, after, part(u, 0.34, 0.52))
    }
}

/// A rod along the thread at this angle, turned around itself some quarters of a turn.
fn rod(angle: f64, quarter: usize) -> [V; 3] {
    let side = |q: usize| {
        let (sin, cos) = (angle + q as f64 * PI / 2.0).sin_cos();
        [cos, sin, 0.0]
    };
    [side(quarter), side(quarter + 1), [0.0, 0.0, 1.0]]
}

fn other_end(axes: [V; 3]) -> [V; 3] {
    let [x, y, z] = axes;
    [x.map(|v| -v), y, z.map(|v| -v)]
}

/// A box looks the same from both ends, and a thin rod after a quarter of a turn: the way round that
/// asks for the least turning, as whether the ends change places, and the quarters.
fn way_round(goal: [V; 3], angle: f64) -> (bool, usize) {
    let ends = goal[2][2] < 0.0;
    let goal = if ends { other_end(goal) } else { goal };
    let like = |q: usize| {
        let start = rod(angle, q);
        (0..3).map(|i| dot(start[i], goal[i])).sum::<f64>()
    };
    let quarter = (0..4).max_by(|&a, &b| like(a).total_cmp(&like(b)));
    (ends, quarter.unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (u32, u32) = (2560, 1440);

    #[test]
    fn threads_become_bars_without_going_through_each_other() {
        for seed in 0..12u32 {
            let mut world = World::new(seed * 131 + 9, seed % 4 == 3);
            world.time = seed as f64 * 211.0;
            world.advance(0.0);
            let first = world.clone();
            let began = std::time::Instant::now();
            let gather = Gather::plan(world, 500.0 + seed as f64 * 37.0);
            let took = began.elapsed();
            let mut worst = 0.0f64;
            let mut before = gather.moment(RODS, 4.5, SIZE).1;
            for i in 0..=420 {
                let u = RODS + (1.0 - RODS) * i as f64 / 420.0;
                let bars: Vec<Bar> = (0..BARS)
                    .filter_map(|k| gather.ways[k].as_ref().map(|(t, w)| gather.pose(k, *t, w, u).0))
                    .collect();
                for (i, a) in bars.iter().enumerate() {
                    for b in &bars[i + 1..] {
                        worst = worst.max(world::touch(a, b, 0.0).map_or(0.0, |t| t.1));
                    }
                }
                // Nothing jumps.
                let now = gather.moment(u, 4.5, SIZE).1;
                for (k, way) in gather.ways.iter().enumerate() {
                    let (a, b) = (&now.bars[k], &before.bars[k]);
                    let far = (0..3).map(|n| (a[0][n] - b[0][n]).abs()).fold(0.0, f32::max);
                    // The same box when its ends change places, which happens once it has arrived.
                    let like = |i: usize| (0..3).map(|n| a[i][n] * b[i][n]).sum::<f32>().abs();
                    let turned = (1..4).map(like).fold(1.0, f32::min);
                    assert!(
                        way.is_none() || far < 0.4 && turned > 0.995,
                        "{seed} {k} at {u}: {far} {turned}"
                    );
                }
                before = now;
            }
            let used = gather.ways.iter().flatten().count();
            println!("{seed}: {used} bars, {worst:.3} deep, {took:?}");
            assert!(used >= 6 && worst < 0.2, "{used} {worst}");

            // It starts as the tunnel, and ends as Deriva goes on.
            let (start, _, shown) = gather.moment(0.0, 4.5, SIZE);
            let tunnel = Tunnel { time: gather.start }.moment(1.0, SIZE);
            assert_eq!(
                (start.look, start.way, start.camera),
                (tunnel.look, tunnel.way, tunnel.camera)
            );
            assert_eq!(shown, 0.0);
            let (_, last, shown) = gather.moment(1.0, 4.5, SIZE);
            let end = gather.end();
            let whole = end.moment(4.5, 1.0, SIZE);
            assert_eq!((last.bars, last.shapes, shown), (whole.bars, whole.shapes, 1.0));
            assert!((end.time - first.time - LONG).abs() < 1e-6);
        }
    }
}
