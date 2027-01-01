//! The backgrounds take turns without a cut: the wave curls up into the tunnel, its threads gather into
//! the bars of Deriva, the bars fall and become the towers of the city, and the roofs of the city
//! swell until they are the wave.

mod fall;
mod gather;
mod morph;
pub mod renderer;

use std::{
    sync::mpsc::{Receiver, TryRecvError, channel},
    time::Duration,
};

use crate::{city::City, drift::world::World, settings::Background, tunnel::Tunnel, wave::spline::Spline};
use fall::{Fall, LEAD};
use gather::Gather;
pub use morph::LONG;
use morph::part;

/// What is on screen. The changes are at `Cycle::age`.
pub enum Stage {
    Wave,
    ToTunnel(Tunnel),
    /// With the way into Deriva, once asked for.
    Tunnel(Tunnel, Option<Receiver<Gather>>),
    ToDrift(Box<Gather>),
    Drift(Box<World>, Option<Plan>),
    ToCity(Box<Fall>),
    City(City),
    ToWave(City),
}

/// The fall of the bars, which another thread works out.
pub struct Plan {
    /// Seconds since it was asked for.
    age: f64,
    fall: Receiver<Option<Fall>>,
}

pub struct Cycle {
    stage: Stage,
    spline: Box<Spline>,
    /// Seconds of the wave, which never stops.
    time: f64,
    /// Seconds into the change.
    age: f64,
    /// Seconds that each background stays, and how many are left.
    every: f64,
    left: f64,
    /// The bars of Deriva tell the hour.
    clock: bool,
    /// Plans in a row that did not work.
    failed: u32,
    random: u32,
}

/// Seconds until the next try when the bars do not fit in the city.
const RETRY: f64 = 4.0;

impl Cycle {
    pub fn new(first: Background, every: f64, clock: bool, seed: u32) -> Self {
        Self {
            stage: match first {
                Background::Wave => Stage::Wave,
                Background::Tunnel => Stage::Tunnel(Tunnel::new(seed), None),
                Background::Drift => Stage::Drift(Box::new(World::new(seed, clock)), None),
                Background::City => Stage::City(City::new(seed)),
            },
            spline: Box::default(),
            time: 0.0,
            age: 0.0,
            every,
            left: every,
            clock,
            failed: 0,
            random: seed,
        }
    }

    pub fn stage(&self) -> &Stage {
        &self.stage
    }

    /// 1 when all that shows is the wave, and 0 when nothing of it does.
    pub fn wave(&self) -> f64 {
        match self.stage {
            Stage::Wave => 1.0,
            Stage::ToTunnel(_) => 1.0 - part(self.age / LONG, 0.3, 0.9),
            Stage::ToWave(_) => part(self.age / LONG, 0.3, 0.9),
            _ => 0.0,
        }
    }

    fn random(&mut self) -> u32 {
        self.random = self.random.wrapping_mul(1664525).wrapping_add(1013904223);
        self.random >> 4
    }

    /// Moves everything `seconds` forward. `hour` is the local time.
    pub fn advance(&mut self, seconds: f64, hour: f64) {
        self.time += seconds;
        self.age += seconds;
        self.left -= seconds;
        let u = self.age / LONG;
        self.stage = match std::mem::replace(&mut self.stage, Stage::Wave) {
            Stage::Wave if self.left <= 0.0 => {
                self.age = 0.0;
                Stage::ToTunnel(Tunnel::new(self.random()))
            }
            Stage::Wave => Stage::Wave,
            Stage::ToTunnel(mut tunnel) => {
                tunnel.advance(seconds);
                if u < 1.0 {
                    Stage::ToTunnel(tunnel)
                } else {
                    self.left = self.every;
                    Stage::Tunnel(tunnel, None)
                }
            }
            Stage::Tunnel(mut tunnel, way) => {
                tunnel.advance(seconds);
                self.gather(tunnel, way)
            }
            Stage::ToDrift(gather) if u < 1.0 => Stage::ToDrift(gather),
            Stage::ToDrift(gather) => {
                self.left = self.every;
                let mut world = Box::new(gather.end());
                world.advance(self.age - LONG);
                Stage::Drift(world, None)
            }
            Stage::Drift(mut world, plan) => {
                world.advance(seconds);
                self.fall(world, plan, seconds, hour)
            }
            Stage::ToCity(fall) if u < 1.0 => Stage::ToCity(fall),
            Stage::ToCity(fall) => {
                self.left = self.every;
                Stage::City(City::at(fall.end() + self.age - LONG))
            }
            Stage::City(mut city) => {
                city.advance(seconds);
                if self.left <= 0.0 && city.steady(LONG) {
                    self.age = 0.0;
                    Stage::ToWave(city)
                } else {
                    Stage::City(city)
                }
            }
            Stage::ToWave(mut city) => {
                city.advance(seconds);
                if u < 1.0 {
                    Stage::ToWave(city)
                } else {
                    self.left = self.every;
                    Stage::Wave
                }
            }
        };
    }

    /// Asks for the way of each thread in time for the change, and begins it when they are ready.
    fn gather(&mut self, tunnel: Tunnel, way: Option<Receiver<Gather>>) -> Stage {
        let Some(way) = way else {
            let way = (self.left <= LEAD).then(|| {
                let mut world = World::new(self.random(), self.clock);
                // Each time with other currents in the fog.
                world.time = (self.random() % 3000) as f64;
                world.advance(0.0);
                let start = tunnel.time + self.left.max(0.0);
                aside(move || Gather::plan(world, start))
            });
            return Stage::Tunnel(tunnel, way);
        };
        if self.left > 0.0 {
            return Stage::Tunnel(tunnel, Some(way));
        }
        match way.try_recv() {
            Ok(mut gather) => {
                gather.begin(&tunnel);
                self.age = 0.0;
                Stage::ToDrift(Box::new(gather))
            }
            Err(TryRecvError::Empty) => Stage::Tunnel(tunnel, Some(way)),
            Err(TryRecvError::Disconnected) => {
                self.left = LEAD + RETRY;
                Stage::Tunnel(tunnel, None)
            }
        }
    }

    /// Asks for a plan in time for the change, and begins it when both are ready.
    fn fall(&mut self, world: Box<World>, plan: Option<Plan>, seconds: f64, hour: f64) -> Stage {
        let Some(mut plan) = plan else {
            let plan = (self.left <= LEAD).then(|| self.plan(&world));
            return Stage::Drift(world, plan);
        };
        plan.age += seconds;
        if plan.age < LEAD {
            return Stage::Drift(world, Some(plan));
        }
        if let Ok(Some(mut fall)) = plan.fall.try_recv()
            && fall.meets(&world, hour)
        {
            self.failed = 0;
            self.age = plan.age - LEAD;
            return Stage::ToCity(Box::new(fall));
        }
        self.failed += 1;
        self.left = LEAD + RETRY;
        Stage::Drift(world, None)
    }

    fn plan(&mut self, world: &World) -> Plan {
        // With at least an hour before the city has to start again.
        let cities: Vec<f64> = (0..24).map(|_| 60.0 + (self.random() % 3400) as f64).collect();
        let (world, strict) = (world.clone(), self.failed < 8);
        let limit = Duration::from_secs_f64(LEAD * 0.5);
        Plan {
            age: 0.0,
            fall: aside(move || Fall::plan(world, &cities, limit, strict)),
        }
    }
}

/// Works something out in another thread. Without a thread there is no answer, and it tries again later.
fn aside<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Receiver<T> {
    let (send, answer) = channel();
    let _ = std::thread::Builder::new().name("plan".into()).spawn(move || {
        lower_priority();
        let _ = send.send(work());
    });
    answer
}

fn lower_priority() {
    use windows::Win32::System::Threading::*;
    let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_take_turns_for_ever() {
        for clock in [false, true] {
            let mut cycle = Cycle::new(Background::Wave, 20.0, clock, 5);
            let name = |c: &Cycle| match c.stage {
                Stage::Wave => 'w',
                Stage::ToTunnel(_) | Stage::ToDrift(_) => '>',
                Stage::Tunnel(..) => 't',
                Stage::Drift(..) => 'd',
                Stage::ToCity(_) => '>',
                Stage::City(_) => 'c',
                Stage::ToWave(_) => '>',
            };
            let (mut seen, mut time) = (String::from("w"), 0.0);
            while seen.len() < 17 && time < 800.0 {
                let waiting = match &cycle.stage {
                    Stage::Tunnel(_, way) => way.is_some() && cycle.left < 0.1,
                    Stage::Drift(_, Some(plan)) => plan.age > LEAD - 0.1,
                    _ => false,
                };
                if waiting {
                    // Here time runs much faster than for the other thread.
                    std::thread::sleep(Duration::from_millis(300));
                }
                cycle.advance(1.0 / 60.0, 4.0);
                time += 1.0 / 60.0;
                if !seen.ends_with(name(&cycle)) {
                    seen.push(name(&cycle));
                }
            }
            println!("{seen} in {time:.0} s");
            assert_eq!(seen, "w>t>d>c>w>t>d>c>w");
        }
    }
}
