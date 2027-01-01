//! Draws the monitor with Direct2D over each frame of the background: a frame with cut corners for
//! each number, with nothing behind but a soft shadow. It is only drawn again when a number
//! moves; the rest of the time it is one picture.

use windows::{
    Win32::Graphics::{
        Direct2D::{Common::*, *},
        Direct3D11::{ID3D11Device, ID3D11Texture2D},
        DirectWrite::*,
        Dxgi::{Common::*, IDXGIDevice, IDXGISurface},
    },
    core::{Interface, Result, w},
};
use windows_numerics::{Matrix3x2, Vector2};

use super::sensors::Reading;

/// Size of each frame, the space between them and to the corner, at 96 dots per inch.
const WIDTH: f32 = 134.0;
const HEIGHT: f32 = 112.0;
const GAP: f32 = 12.0;
const MARGIN: f32 = 28.0;
/// How much the corners are cut.
const CUT: f32 = 15.0;
/// Room around the frames for the shadow.
const PAD: f32 = 20.0;
/// From the frame to what is inside.
const INSET: f32 = 15.0;
/// Marks in the bar of each load.
const MARKS: usize = 21;

const FULL_WIDTH: f32 = 3.0 * WIDTH + 2.0 * GAP + 2.0 * PAD;
const FULL_HEIGHT: f32 = HEIGHT + 2.0 * PAD;

/// The colour of the frames and the bars.
pub type Accent = [f32; 3];
/// The glass of Deriva.
pub const CYAN: Accent = [0.55, 0.92, 0.96];
/// The wave changes its colours, and white goes with all of them.
pub const WHITE: Accent = [0.94, 0.96, 1.0];

pub struct Widget {
    context: ID2D1DeviceContext,
    factory: ID2D1Factory1,
    write: IDWriteFactory,
    fonts: Fonts,
    /// It may change while the background turns into another one.
    pub accent: Accent,
    /// The frame of the window. It must go before the window changes its size.
    target: Option<ID2D1Bitmap1>,
    card: Option<Card>,
}

struct Fonts {
    number: IDWriteTextFormat,
    unit: IDWriteTextFormat,
    label: IDWriteTextFormat,
    detail: IDWriteTextFormat,
}

struct Card {
    /// The lines and the text, and the same with their shadow.
    ink: ID2D1Bitmap1,
    picture: ID2D1Bitmap1,
    shadow: ID2D1Effect,
    scale: f32,
    /// Seconds since the last look at the numbers.
    waited: f64,
    /// What the picture shows.
    loads: [f32; 3],
    reading: Reading,
    accent: Accent,
}

impl Widget {
    pub fn new(device: &ID3D11Device, accent: Accent) -> Result<Self> {
        unsafe {
            let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let context = factory
                .CreateDevice(&device.cast::<IDXGIDevice>()?)?
                .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            // Over transparency ClearType leaves coloured edges.
            context.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let font = |weight, size| -> Result<IDWriteTextFormat> {
                // It comes with Windows since version 1709.
                let format = write.CreateTextFormat(
                    w!("Bahnschrift"),
                    None,
                    weight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    w!("es"),
                )?;
                format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                Ok(format)
            };
            Ok(Self {
                fonts: Fonts {
                    number: font(DWRITE_FONT_WEIGHT_LIGHT, 38.0)?,
                    unit: font(DWRITE_FONT_WEIGHT_LIGHT, 15.0)?,
                    label: font(DWRITE_FONT_WEIGHT_SEMI_BOLD, 10.5)?,
                    detail: font(DWRITE_FONT_WEIGHT_NORMAL, 10.5)?,
                },
                context,
                factory,
                write,
                accent,
                target: None,
                card: None,
            })
        }
    }

    /// Lets go of the window's frame.
    pub fn release(&mut self) {
        self.target = None;
        unsafe { self.context.SetTarget(None) };
    }

    /// Draws the monitor with its top right corner near `corner`, in pixels. `elapsed` are the
    /// seconds since the last frame and `fade` goes from 0 to 1.
    pub fn draw(
        &mut self,
        output: &ID3D11Texture2D,
        corner: (f32, f32),
        scale: f32,
        reading: &Reading,
        elapsed: f64,
        fade: f32,
    ) -> Result<()> {
        self.update_card(scale, reading, elapsed)?;
        if self.target.is_none() {
            let surface: IDXGISurface = output.cast()?;
            let about = properties(
                D2D1_ALPHA_MODE_IGNORE,
                D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
            );
            self.target = Some(unsafe { self.context.CreateBitmapFromDxgiSurface(&surface, Some(&about))? });
        }
        let card = self.card.as_ref().unwrap();
        let size = unsafe { card.picture.GetPixelSize() };
        // Whole pixels keep the lines sharp.
        let left = (corner.0 - (FULL_WIDTH - PAD + MARGIN) * scale)
            .max(-PAD * scale)
            .round();
        let top = (corner.1 + (MARGIN - PAD) * scale).round();
        let to = D2D_RECT_F {
            left,
            top,
            right: left + size.width as f32,
            bottom: top + size.height as f32,
        };
        unsafe {
            self.context.SetTarget(self.target.as_ref().unwrap());
            self.context.BeginDraw();
            self.context.SetTransform(&Matrix3x2::identity());
            self.context.DrawBitmap(
                &card.picture,
                Some(&to),
                fade,
                D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                None,
                None,
            );
            let result = self.context.EndDraw(None, None);
            self.context.SetTarget(None);
            result
        }
    }

    fn update_card(&mut self, scale: f32, reading: &Reading, elapsed: f64) -> Result<()> {
        let goals = [reading.cpu, reading.gpu, reading.ram].map(|v| v.unwrap_or(0.0));
        if let Some(card) = self.card.as_mut().filter(|c| c.scale == scale) {
            // So little movement looks smooth at 20 frames per second, and costs much less.
            card.waited += elapsed;
            if card.waited < 0.05 {
                return Ok(());
            }
        }
        let old = self.card.take().filter(|c| c.scale == scale);
        let elapsed = old.as_ref().map_or(elapsed, |c| c.waited);
        let before = old.as_ref().map_or([0.0; 3], |c| c.loads);
        // The numbers glide to the new value in about half a second.
        let step = 1.0 - (-elapsed * 7.0).exp() as f32;
        let loads: [f32; 3] = std::array::from_fn(|i| {
            let left = goals[i] - before[i];
            if left.abs() < 0.004 {
                goals[i]
            } else {
                before[i] + left * step
            }
        });
        let same = old
            .as_ref()
            .is_some_and(|c| c.loads == loads && c.reading == *reading && c.accent == self.accent);
        let mut card = match old {
            Some(card) => card,
            None => self.new_card(scale)?,
        };
        card.waited = 0.0;
        if !same {
            card.loads = loads;
            card.reading = *reading;
            card.accent = self.accent;
            self.paint(&card)?;
        }
        self.card = Some(card);
        Ok(())
    }

    fn new_card(&self, scale: f32) -> Result<Card> {
        let size = D2D_SIZE_U {
            width: (FULL_WIDTH * scale).ceil() as u32,
            height: (FULL_HEIGHT * scale).ceil() as u32,
        };
        let about = properties(D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BITMAP_OPTIONS_TARGET);
        unsafe {
            let ink = self.context.CreateBitmap(size, None, 0, &about)?;
            let shadow = self.context.CreateEffect(&CLSID_D2D1Shadow)?;
            shadow.SetInput(0, &ink, true);
            shadow.SetValue(
                D2D1_SHADOW_PROP_BLUR_STANDARD_DEVIATION.0 as u32,
                D2D1_PROPERTY_TYPE_FLOAT,
                &(4.0 * scale).to_ne_bytes(),
            )?;
            Ok(Card {
                picture: self.context.CreateBitmap(size, None, 0, &about)?,
                ink,
                shadow,
                scale,
                waited: 0.0,
                loads: [0.0; 3],
                reading: Reading::default(),
                accent: self.accent,
            })
        }
    }

    fn paint(&self, card: &Card) -> Result<()> {
        let c = &self.context;
        unsafe {
            c.SetTarget(&card.ink);
            c.BeginDraw();
            c.Clear(None);
            let drawn = self.paint_ink(card);
            let ended = c.EndDraw(None, None);
            c.SetTarget(None);
            drawn.and(ended)?;

            // Light lines would get lost over the bright parts of the background.
            let shadow = card.shadow.GetOutput()?;
            c.SetTarget(&card.picture);
            c.BeginDraw();
            c.SetTransform(&Matrix3x2::identity());
            c.Clear(None);
            let (exact, over) = (
                D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                D2D1_COMPOSITE_MODE_SOURCE_OVER,
            );
            for _ in 0..4 {
                c.DrawImage(&shadow, None, None, exact, over);
            }
            c.DrawImage(&card.ink, None, None, exact, over);
            let ended = c.EndDraw(None, None);
            c.SetTarget(None);
            ended
        }
    }

    unsafe fn paint_ink(&self, card: &Card) -> Result<()> {
        let r = &card.reading;
        let known = [r.cpu, r.gpu, r.ram].map(|v| v.is_some());
        let details = [
            r.cpu_ghz.map(|v| format!("{} GHz", decimal(v))),
            r.gpu_celsius.map(|v| format!("{v:.0} °C")),
            r.ram
                .map(|_| format!("{} / {:.0} GB", decimal(r.ram_used_gb), r.ram_total_gb)),
        ];
        for (i, name) in ["CPU", "GPU", "RAM"].into_iter().enumerate() {
            let x = PAD + i as f32 * (WIDTH + GAP);
            let detail = details[i].as_deref().unwrap_or("");
            unsafe {
                self.context
                    .SetTransform(&(Matrix3x2::translation(x, PAD) * Matrix3x2::scale(card.scale, card.scale)));
                self.paint_one(name, known[i].then_some(card.loads[i]), detail)?;
            }
        }
        Ok(())
    }

    /// One frame, with its corner at 0, 0.
    unsafe fn paint_one(&self, name: &str, load: Option<f32>, detail: &str) -> Result<()> {
        let c = &self.context;
        let brush = |[r, g, b]: Accent, a| unsafe { c.CreateSolidColorBrush(&D2D1_COLOR_F { r, g, b, a }, None) };
        let white = [1.0; 3];
        let accent = brush(self.accent, 1.0)?;
        let bright = brush(white, 0.97)?;
        let (w, h) = (WIDTH - 0.5, HEIGHT - 0.5);
        unsafe {
            // Two opposite corners are cut.
            let frame = [
                (CUT, 0.5),
                (w, 0.5),
                (w, h - CUT),
                (w - CUT, h),
                (0.5, h),
                (0.5, CUT),
                (CUT, 0.5),
            ];
            c.DrawGeometry(&self.lines(&frame)?, &brush(self.accent, 0.62)?, 1.0, None);
            // The cuts stand out.
            let corner = |points: &[(f32, f32)]| -> Result<()> {
                c.DrawGeometry(&self.lines(points)?, &accent, 2.0, None);
                Ok(())
            };
            corner(&[(0.5, CUT + 8.0), (0.5, CUT), (CUT, 0.5), (CUT + 22.0, 0.5)])?;
            corner(&[(w, h - CUT - 8.0), (w, h - CUT), (w - CUT, h), (w - CUT - 22.0, h)])?;

            self.text(name, &self.fonts.label, INSET, 13.0, 1.8, &accent)?;
            let number = load.map_or("–".into(), |v| format!("{:.0}", v * 100.0));
            let end = self.text(&number, &self.fonts.number, INSET - 2.0, 24.0, -0.5, &bright)?;
            if load.is_some() {
                self.text("%", &self.fonts.unit, end + 3.0, 45.5, 0.0, &brush(white, 0.8)?)?;
            }

            let step = (WIDTH - 2.0 * INSET) / MARKS as f32;
            let full = load.unwrap_or(0.0) * MARKS as f32;
            let unlit = brush(white, 0.26)?;
            let light = brush(self.accent, 1.0)?;
            for i in 0..MARKS {
                let x = INSET + i as f32 * step;
                let mark = D2D_RECT_F {
                    left: x,
                    top: 73.0,
                    right: x + 2.4,
                    bottom: 80.0,
                };
                c.FillRectangle(&mark, &unlit);
                // The last one lights up little by little.
                let lit = (full - i as f32).clamp(0.0, 1.0);
                if lit > 0.0 {
                    light.SetOpacity(lit);
                    c.FillRectangle(&mark, &light);
                }
            }
            self.text(detail, &self.fonts.detail, INSET, 87.0, 0.5, &brush(white, 0.86)?)?;
        }
        Ok(())
    }

    /// Draws one line of text from its top left corner and returns where it ends.
    unsafe fn text(
        &self,
        text: &str,
        font: &IDWriteTextFormat,
        x: f32,
        y: f32,
        spacing: f32,
        brush: &ID2D1SolidColorBrush,
    ) -> Result<f32> {
        let text: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            let layout = self.write.CreateTextLayout(&text, font, WIDTH, HEIGHT)?;
            let all = DWRITE_TEXT_RANGE {
                startPosition: 0,
                length: text.len() as u32,
            };
            layout
                .cast::<IDWriteTextLayout1>()?
                .SetCharacterSpacing(0.0, spacing, 0.0, all)?;
            let mut size = DWRITE_TEXT_METRICS::default();
            layout.GetMetrics(&mut size)?;
            self.context
                .DrawTextLayout(Vector2 { X: x, Y: y }, &layout, brush, D2D1_DRAW_TEXT_OPTIONS_NONE);
            Ok(x + size.width)
        }
    }

    fn lines(&self, points: &[(f32, f32)]) -> Result<ID2D1PathGeometry1> {
        let point = |&(x, y): &(f32, f32)| Vector2 { X: x, Y: y };
        unsafe {
            let path = self.factory.CreatePathGeometry()?;
            let sink = path.Open()?;
            sink.BeginFigure(point(&points[0]), D2D1_FIGURE_BEGIN_HOLLOW);
            sink.AddLines(&points[1..].iter().map(point).collect::<Vec<_>>());
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            sink.Close()?;
            Ok(path)
        }
    }
}

fn properties(alpha: D2D1_ALPHA_MODE, options: D2D1_BITMAP_OPTIONS) -> D2D1_BITMAP_PROPERTIES1 {
    D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: alpha,
        },
        dpiX: 96.0,
        dpiY: 96.0,
        bitmapOptions: options,
        ..Default::default()
    }
}

/// With one decimal and the Spanish comma.
fn decimal(v: f32) -> String {
    format!("{v:.1}").replace('.', ",")
}
