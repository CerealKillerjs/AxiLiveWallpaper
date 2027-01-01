//! Draws the backgrounds that take turns, all with the same device, so that while one turns into the
//! next both are on screen.

use windows::{
    Win32::Graphics::{Direct3D11::*, Dxgi::Common::DXGI_FORMAT_R32G32_FLOAT},
    core::Result,
};

use super::{
    Cycle, Stage,
    morph::{self, CELLS, Ground, LONG, part},
};
use crate::{
    city,
    drift::world,
    film,
    gpu::{self, Picture, write_rows},
    tunnel,
    wave::{
        self,
        look::{Look, night, shade},
        renderer::Scene,
    },
};

/// What does not depend on the animation.
pub struct View<'a> {
    pub look: &'a Look,
    /// Local time.
    pub hour: f64,
    pub size: (u32, u32),
    /// Seconds between frames.
    pub period: f64,
    /// How far the background has appeared, and the ribbon of the wave.
    pub fade: f64,
    pub reveal: f64,
    /// 1 at 96 dpi.
    pub scale: f32,
}

pub struct Renderer {
    pub device: ID3D11Device,
    pub context: ID3D11DeviceContext,
    wave: wave::renderer::Renderer,
    tunnel: film::Renderer<tunnel::Moment>,
    drift: film::Renderer<world::Moment>,
    city: film::Renderer<city::Moment>,
    between: film::Renderer<morph::Moment>,
    /// The detail of the last one drawn.
    detail: usize,
    ground: Box<Ground>,
    table: (ID3D11Texture2D, ID3D11ShaderResourceView),
    /// The other background, under the ribbon.
    film: Option<Picture>,
}

impl Renderer {
    pub fn new() -> Result<Self> {
        let (device, context) = gpu::device()?;
        Self::with(device, context)
    }

    /// Everything is made ready now, so that no change has to wait for it.
    pub fn with(device: ID3D11Device, context: ID3D11DeviceContext) -> Result<Self> {
        let mut wave = wave::renderer::Renderer::with(device.clone(), context.clone())?;
        wave.prepare_changes()?;
        let mut renderer = Self {
            wave,
            tunnel: film::Renderer::with(device.clone(), context.clone())?,
            drift: film::Renderer::with(device.clone(), context.clone())?,
            city: film::Renderer::with(device.clone(), context.clone())?,
            between: film::Renderer::with(device.clone(), context.clone())?,
            detail: 0,
            ground: vec![[0.0; 2]; CELLS * CELLS].try_into().unwrap(),
            table: gpu::table(&device, (CELLS, CELLS), DXGI_FORMAT_R32G32_FLOAT)?,
            film: None,
            device,
            context,
        };
        renderer.raise_ground()?;
        renderer.tunnel.warm_up(&Default::default())?;
        renderer.drift.warm_up(&Default::default())?;
        renderer
            .city
            .warm_up(&city::City::at(100.0).moment(0.0, 1.0, (16, 16)))?;
        renderer.between.warm_up(&Default::default())?;
        Ok(renderer)
    }

    /// Detail of the last scene, and the milliseconds that the graphics card took for it.
    pub fn effort(&self, stage: &Stage) -> (usize, f64) {
        match stage {
            Stage::Wave => (0, 0.0),
            Stage::ToTunnel(_) | Stage::Tunnel(..) => (self.tunnel.detail(), self.tunnel.time),
            // While one turns into the other, both are drawn.
            Stage::ToDrift(_) => (self.drift.detail(), self.tunnel.time + self.drift.time),
            Stage::Drift(..) => (self.drift.detail(), self.drift.time),
            Stage::City(_) => (self.city.detail(), self.city.time),
            Stage::ToCity(_) | Stage::ToWave(_) => (self.between.detail(), self.between.time),
        }
    }

    /// Hands the heights of the blocks to the shader.
    fn raise_ground(&self) -> Result<()> {
        unsafe {
            write_rows(&self.context, (&self.table.0).into(), &self.ground[..], CELLS)?;
            self.context
                .PSSetShaderResources(2, Some(&[Some(self.table.1.clone())]));
        }
        Ok(())
    }

    /// Draws one frame into `output`.
    pub fn draw(&mut self, cycle: &mut Cycle, view: &View, output: &ID3D11Texture2D) -> Result<()> {
        let &View { size, period, .. } = view;
        let u = (cycle.age / LONG).min(1.0);
        // Only what is on screen keeps its memory.
        let [wave, tunnel, drift, city, between] = match cycle.stage {
            Stage::Wave => [true, false, false, false, false],
            Stage::ToTunnel(_) => [true, true, false, false, false],
            Stage::Tunnel(..) => [false, true, false, false, false],
            Stage::ToDrift(_) => [false, true, true, false, false],
            Stage::Drift(..) => [false, false, true, false, false],
            Stage::ToCity(_) => [false, false, false, false, true],
            Stage::City(_) => [false, false, false, true, false],
            Stage::ToWave(_) => [true, false, false, false, true],
        };
        if !wave {
            self.wave.release();
        }
        if !tunnel {
            self.tunnel.release();
        }
        if !drift {
            self.drift.release();
        }
        if !city {
            self.city.release();
        }
        if !between {
            self.between.release();
        }
        if !(wave && (tunnel || between)) {
            self.film = None;
        } else if self.film.as_ref().is_none_or(|f| f.size != size) {
            self.film = None;
            self.film = Some(gpu::picture(&self.device, size)?);
        }

        let night = night(view.look, view.hour);
        let mut scene = Scene {
            shade: shade(view.look, view.hour),
            time: cycle.time,
            fade: view.fade,
            reveal: view.reveal,
            particles: view.look.particles,
            scale: view.scale,
        };
        // A change is short, so it may use twice the time of a background that stays.
        let rushed = period * 2.0;
        match &cycle.stage {
            Stage::Wave => self.wave.draw(&scene, &mut cycle.spline, output, size)?,
            Stage::ToTunnel(tunnel) => {
                let film = self.film.as_ref().unwrap();
                let moment = tunnel.moment(1.0, size);
                let change = morph::curling(&moment, tunnel.time, u, size);
                // At first the plate hides everything.
                if change.cover < 1.0 {
                    self.tunnel.start_from(self.detail);
                    self.tunnel.draw(&moment, &film.texture, size, period)?;
                    self.detail = self.tunnel.detail();
                }
                scene.reveal = 1.0 - part(u, 0.0, 0.30);
                let over = Some((&change, &film.read));
                self.wave.draw_over(&scene, &mut cycle.spline, over, output, size)?;
            }
            Stage::Tunnel(tunnel, _) => {
                self.tunnel.start_from(self.detail);
                let moment = tunnel.moment(view.fade, size);
                self.tunnel.draw(&moment, output, size, period)?;
                self.detail = self.tunnel.detail();
            }
            Stage::ToDrift(gather) => {
                let (before, after, shown) = gather.moment(u, view.hour, size);
                if shown < 1.0 {
                    self.tunnel.draw(&before, output, size, period)?;
                    self.detail = self.tunnel.detail();
                } else {
                    self.tunnel.release();
                }
                if shown > 0.0 {
                    self.drift.start_from(self.detail);
                    self.drift.draw_over(&after, shown, output, size, period)?;
                    self.detail = self.drift.detail();
                }
            }
            Stage::Drift(world, _) => {
                self.drift.start_from(self.detail);
                let moment = world.moment(view.hour, view.fade, size);
                self.drift.draw(&moment, output, size, period)?;
                self.detail = self.drift.detail();
            }
            Stage::ToCity(fall) => {
                let moment = fall.moment(u, night, size, &mut self.ground);
                self.raise_ground()?;
                self.between.start_from(self.detail);
                self.between.draw(&moment, output, size, rushed)?;
                self.detail = self.between.detail();
            }
            Stage::City(city) => {
                self.city.start_from(self.detail);
                self.city
                    .draw(&city.moment(night, view.fade, size), output, size, period)?;
                self.detail = self.city.detail();
            }
            Stage::ToWave(city) => {
                let film = self.film.as_ref().unwrap();
                let (moment, change) = morph::swelling(city.time(), u, night, size, &mut self.ground);
                // At the end the plate hides everything.
                if change.cover < 1.0 {
                    self.raise_ground()?;
                    self.between.start_from(self.detail);
                    self.between.draw(&moment, &film.texture, size, rushed)?;
                    self.detail = self.between.detail();
                }
                scene.reveal = part(u, 0.70, 1.0);
                let over = Some((&change, &film.read));
                self.wave.draw_over(&scene, &mut cycle.spline, over, output, size)?;
            }
        }
        Ok(())
    }
}
