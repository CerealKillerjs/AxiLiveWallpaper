//! Deriva: a slow fall through fog between bars of glass.

pub mod world;

use crate::film::{Detail, Moment, shader};

impl Moment for world::Moment {
    const SCENES: &[&[u8]] = &[shader!("DriftScenePS"), shader!("DriftSceneLightPS")];
    #[rustfmt::skip]
    const DETAILS: &[Detail] = &[
        Detail { divide: 2, scene: 0, fine: true },
        Detail { divide: 2, scene: 1, fine: false },
        Detail { divide: 3, scene: 1, fine: false },
        Detail { divide: 4, scene: 1, fine: false },
    ];

    fn target(&mut self) -> &mut [f32; 4] {
        &mut self.target
    }
}
