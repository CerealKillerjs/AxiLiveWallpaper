//! Draws the card with Direct2D over each frame of the background. The card itself is only drawn
//! again when a number moves; the rest of the time it is one picture.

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

/// Size of the card and distance to the corner, at 96 dots per inch.
const WIDTH: f32 = 336.0;
const HEIGHT: f32 = 150.0;
const MARGIN: f32 = 28.0;
const RADIUS: f32 = 33.0;

/// The colour of the rings and their glow.
pub type Accent = [f32; 3];
/// The glass of Deriva.
pub const CYAN: Accent = [0.50, 0.90, 0.95];
/// The wave changes its colours, and white goes with all of them.
pub const WHITE: Accent = [0.94, 0.96, 1.0];

pub struct Widget {
    context: ID2D1DeviceContext,
    factory: ID2D1Factory1,
    round: ID2D1StrokeStyle1,
    fonts: Fonts,
    accent: Accent,
    /// The frame of the window. It must go before the window changes its size.
    target: Option<ID2D1Bitmap1>,
    card: Option<Card>,
}

struct Fonts {
    number: IDWriteTextFormat,
    label: IDWriteTextFormat,
    detail: IDWriteTextFormat,
}

struct Card {
    picture: ID2D1Bitmap1,
    scale: f32,
    /// What the picture shows.
    loads: [f32; 3],
    reading: Reading,
}

impl Widget {
    pub fn new(device: &ID3D11Device, accent: Accent) -> Result<Self> {
        unsafe {
            let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let context = factory
                .CreateDevice(&device.cast::<IDXGIDevice>()?)?
                .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            // The card is transparent, where ClearType leaves coloured edges.
            context.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let round = factory.CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES1 {
                    startCap: D2D1_CAP_STYLE_ROUND,
                    endCap: D2D1_CAP_STYLE_ROUND,
                    miterLimit: 10.0,
                    ..Default::default()
                },
                None,
            )?;
            let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let font = |weight, size| -> Result<IDWriteTextFormat> {
                let format = write.CreateTextFormat(
                    w!("Segoe UI"),
                    None,
                    weight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    w!("es"),
                )?;
                format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
                format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                Ok(format)
            };
            Ok(Self {
                fonts: Fonts {
                    number: font(DWRITE_FONT_WEIGHT_LIGHT, 23.0)?,
                    label: font(DWRITE_FONT_WEIGHT_SEMI_BOLD, 11.5)?,
                    detail: font(DWRITE_FONT_WEIGHT_NORMAL, 11.5)?,
                },
                context,
                factory,
                round,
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

    /// Draws the card with its top right corner near `corner`, in pixels. `elapsed` are the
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
            let about = properties(D2D1_ALPHA_MODE_IGNORE);
            self.target = Some(unsafe { self.context.CreateBitmapFromDxgiSurface(&surface, Some(&about))? });
        }
        let card = self.card.as_ref().unwrap();
        let size = unsafe { card.picture.GetPixelSize() };
        // Whole pixels keep the text sharp.
        let left = (corner.0 - (WIDTH + MARGIN) * scale).max(0.0).round();
        let top = (corner.1 + MARGIN * scale).round();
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
        let old = self.card.take().filter(|c| c.scale == scale);
        let before = old.as_ref().map_or([0.0; 3], |c| c.loads);
        // The rings glide to the new value in about half a second.
        let step = 1.0 - (-elapsed * 7.0).exp() as f32;
        let loads: [f32; 3] = std::array::from_fn(|i| {
            let left = goals[i] - before[i];
            if left.abs() < 0.002 {
                goals[i]
            } else {
                before[i] + left * step
            }
        });
        if let Some(card) = old {
            if card.loads == loads && card.reading == *reading {
                self.card = Some(card);
                return Ok(());
            }
            self.paint(&card.picture, scale, loads, reading)?;
            self.card = Some(Card {
                loads,
                reading: *reading,
                ..card
            });
            return Ok(());
        }
        let size = D2D_SIZE_U {
            width: (WIDTH * scale).ceil() as u32,
            height: (HEIGHT * scale).ceil() as u32,
        };
        let about = D2D1_BITMAP_PROPERTIES1 {
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
            ..properties(D2D1_ALPHA_MODE_PREMULTIPLIED)
        };
        let picture = unsafe { self.context.CreateBitmap(size, None, 0, &about)? };
        self.paint(&picture, scale, loads, reading)?;
        self.card = Some(Card {
            picture,
            scale,
            loads,
            reading: *reading,
        });
        Ok(())
    }

    fn paint(&self, picture: &ID2D1Bitmap1, scale: f32, loads: [f32; 3], r: &Reading) -> Result<()> {
        let c = &self.context;
        unsafe {
            c.SetTarget(picture);
            c.BeginDraw();
            c.SetTransform(&Matrix3x2::scale(scale, scale));
            c.Clear(None);
            let drawn = self.paint_inside(loads, r);
            let ended = c.EndDraw(None, None);
            c.SetTarget(None);
            drawn.and(ended)
        }
    }

    unsafe fn paint_inside(&self, loads: [f32; 3], r: &Reading) -> Result<()> {
        let c = &self.context;
        let brush = |[r, g, b]: Accent, a| unsafe { c.CreateSolidColorBrush(&D2D1_COLOR_F { r, g, b, a }, None) };
        let glass = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: 0.5,
                top: 0.5,
                right: WIDTH - 0.5,
                bottom: HEIGHT - 0.5,
            },
            radiusX: 18.0,
            radiusY: 18.0,
        };
        let bright = brush([1.0; 3], 0.96)?;
        let soft = brush([1.0; 3], 0.66)?;
        let track = brush([1.0; 3], 0.13)?;
        let accent = brush(self.accent, 1.0)?;
        let halo = brush(self.accent, 0.16)?;
        unsafe {
            c.FillRoundedRectangle(&glass, &brush([0.015, 0.06, 0.09], 0.52)?);
            c.DrawRoundedRectangle(&glass, &brush(self.accent, 0.24)?, 1.0, None);
        }
        let details = [
            r.cpu_ghz.map(|v| format!("{} GHz", decimal(v))),
            r.gpu_celsius.map(|v| format!("{v:.0} °C")),
            r.ram
                .map(|_| format!("{} / {:.0} GB", decimal(r.ram_used_gb), r.ram_total_gb)),
        ];
        let known = [r.cpu, r.gpu, r.ram].map(|v| v.is_some());
        for (i, name) in ["CPU", "GPU", "RAM"].into_iter().enumerate() {
            let x = WIDTH / 2.0 + (i as f32 - 1.0) * 106.0;
            let center = Vector2 { X: x, Y: 53.0 };
            let circle = D2D1_ELLIPSE {
                point: center,
                radiusX: RADIUS,
                radiusY: RADIUS,
            };
            unsafe {
                c.DrawEllipse(&circle, &track, 4.0, None);
                if loads[i] > 0.004 {
                    let arc = self.arc(center, loads[i])?;
                    c.DrawGeometry(&arc, &halo, 10.0, &self.round);
                    c.DrawGeometry(&arc, &accent, 4.0, &self.round);
                }
                let number = match known[i] {
                    true => format!("{:.0}%", loads[i] * 100.0),
                    false => "–".into(),
                };
                self.text(&number, &self.fonts.number, x, 52.0, &bright);
                self.text(name, &self.fonts.label, x, 106.0, &bright);
                let detail = details[i].as_deref().unwrap_or("");
                self.text(detail, &self.fonts.detail, x, 124.0, &soft);
            }
        }
        Ok(())
    }

    /// One line centred at a point.
    unsafe fn text(&self, text: &str, font: &IDWriteTextFormat, x: f32, y: f32, brush: &ID2D1SolidColorBrush) {
        let text: Vec<u16> = text.encode_utf16().collect();
        let around = D2D_RECT_F {
            left: x - 52.0,
            top: y - 16.0,
            right: x + 52.0,
            bottom: y + 16.0,
        };
        unsafe {
            self.context.DrawText(
                &text,
                font,
                &around,
                brush,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
                DWRITE_MEASURING_MODE_NATURAL,
            )
        };
    }

    /// Clockwise from the top.
    fn arc(&self, center: Vector2, part: f32) -> Result<ID2D1PathGeometry1> {
        // A whole turn would end where it starts and draw nothing.
        let part = part.min(0.9995);
        let (sin, cos) = (part * std::f32::consts::TAU).sin_cos();
        unsafe {
            let path = self.factory.CreatePathGeometry()?;
            let sink = path.Open()?;
            let start = Vector2 {
                X: center.X,
                Y: center.Y - RADIUS,
            };
            sink.BeginFigure(start, D2D1_FIGURE_BEGIN_HOLLOW);
            sink.AddArc(&D2D1_ARC_SEGMENT {
                point: Vector2 {
                    X: center.X + sin * RADIUS,
                    Y: center.Y - cos * RADIUS,
                },
                size: D2D_SIZE_F {
                    width: RADIUS,
                    height: RADIUS,
                },
                rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                arcSize: if part > 0.5 {
                    D2D1_ARC_SIZE_LARGE
                } else {
                    D2D1_ARC_SIZE_SMALL
                },
            });
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            sink.Close()?;
            Ok(path)
        }
    }
}

fn properties(alpha: D2D1_ALPHA_MODE) -> D2D1_BITMAP_PROPERTIES1 {
    D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: alpha,
        },
        dpiX: 96.0,
        dpiY: 96.0,
        bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
        ..Default::default()
    }
}

/// With one decimal and the Spanish comma.
fn decimal(v: f32) -> String {
    format!("{v:.1}").replace('.', ",")
}
