//! Measures how long the graphics card takes, without ever waiting for it.

use windows::{Win32::Graphics::Direct3D11::*, core::Result};

use crate::gpu::made;

/// The results arrive a few frames later.
const FRAMES: usize = 6;

struct Queries {
    clock: ID3D11Query,
    start: ID3D11Query,
    end: ID3D11Query,
}

pub struct Meter {
    queries: Vec<Queries>,
    /// The oldest frame without a result, and how many there are.
    first: usize,
    waiting: usize,
    measuring: bool,
    samples: Vec<f64>,
}

impl Meter {
    pub fn new(device: &ID3D11Device) -> Result<Self> {
        let query = |kind| {
            let desc = D3D11_QUERY_DESC {
                Query: kind,
                MiscFlags: 0,
            };
            made(|o| unsafe { device.CreateQuery(&desc, Some(o)) })
        };
        let queries = (0..FRAMES).map(|_| {
            Ok(Queries {
                clock: query(D3D11_QUERY_TIMESTAMP_DISJOINT)?,
                start: query(D3D11_QUERY_TIMESTAMP)?,
                end: query(D3D11_QUERY_TIMESTAMP)?,
            })
        });
        Ok(Self {
            queries: queries.collect::<Result<_>>()?,
            first: 0,
            waiting: 0,
            measuring: false,
            samples: vec![],
        })
    }

    pub fn begin(&mut self, context: &ID3D11DeviceContext) {
        while self.waiting > 0 {
            let Some(sample) = read(context, &self.queries[self.first]) else {
                break;
            };
            self.samples.extend(sample);
            self.first = (self.first + 1) % FRAMES;
            self.waiting -= 1;
        }
        self.measuring = self.waiting < FRAMES;
        if self.measuring {
            let q = &self.queries[(self.first + self.waiting) % FRAMES];
            unsafe {
                context.Begin(&q.clock);
                context.End(&q.start);
            }
        }
    }

    pub fn end(&mut self, context: &ID3D11DeviceContext) {
        if self.measuring {
            let q = &self.queries[(self.first + self.waiting) % FRAMES];
            unsafe {
                context.End(&q.end);
                context.End(&q.clock);
            }
            self.waiting += 1;
        }
    }

    /// The usual milliseconds per frame, once there are `count` new frames.
    pub fn take(&mut self, count: usize) -> Option<f64> {
        if self.samples.len() < count {
            return None;
        }
        self.samples.sort_by(f64::total_cmp);
        let middle = self.samples[self.samples.len() / 2];
        self.samples.clear();
        Some(middle)
    }

    /// Forgets everything measured, also what has not arrived yet.
    pub fn restart(&mut self) {
        self.samples.clear();
        self.first = (self.first + self.waiting) % FRAMES;
        self.waiting = 0;
    }
}

/// None while there is no result, and Some(None) when Windows says it is not reliable.
fn read(context: &ID3D11DeviceContext, q: &Queries) -> Option<Option<f64>> {
    let flags = D3D11_ASYNC_GETDATA_DONOTFLUSH.0 as u32;
    let mut clock = D3D11_QUERY_DATA_TIMESTAMP_DISJOINT::default();
    let (mut start, mut end) = (0u64, 0u64);
    unsafe {
        // Not ready counts as success and leaves the zeros.
        let size = size_of_val(&clock) as u32;
        context
            .GetData(&q.clock, Some((&raw mut clock).cast()), size, flags)
            .ok()?;
        context
            .GetData(&q.start, Some((&raw mut start).cast()), 8, flags)
            .ok()?;
        context.GetData(&q.end, Some((&raw mut end).cast()), 8, flags).ok()?;
    }
    if clock.Frequency == 0 || start == 0 || end == 0 {
        return None;
    }
    let reliable = !clock.Disjoint.as_bool() && end >= start;
    Some(reliable.then(|| (end - start) as f64 / clock.Frequency as f64 * 1000.0))
}
