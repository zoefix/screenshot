//! Draws shapes and words with Direct2D. Lengths are points.

use std::fmt;

use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BEZIER_SEGMENT, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED,
    D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1, D2D1_CAP_STYLE_ROUND,
    D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_ELLIPSE, D2D1_LINE_JOIN_ROUND,
    D2D1_PRIMITIVE_BLEND_COPY, D2D1_PRIMITIVE_BLEND_SOURCE_OVER, D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, ID2D1DeviceContext, ID2D1PathGeometry, ID2D1SolidColorBrush,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Dxgi::IDXGISurface;
use windows::core::Result;
use windows_numerics::{Matrix3x2, Vector2};

use super::{Font, Letters, Weight};
use crate::contrast::Contrast;

/// The system's corner of macOS, which the finished image gets as well: cubics from one edge to the other, as distances
/// from the corner along both edges, for a radius of 1.
pub const CORNER: [(f32, f32); 10] = [
    (1.528_665, 0.0),
    (1.088_49, 0.0),
    (0.868_407, 0.0),
    (0.631_494, 0.074_911),
    (0.372_824, 0.169_06),
    (0.169_06, 0.372_824),
    (0.074_911, 0.631_494),
    (0.0, 0.868_407),
    (0.0, 1.088_49),
    (0.0, 1.528_665),
];

/// Red, green, blue and opacity, from 0 to 1.
pub type Paint = [f32; 4];

pub fn white(opacity: f32) -> Paint {
    [1.0, 1.0, 1.0, opacity]
}

/// A part of a drawing that is no rectangle.
#[derive(Debug, Clone, Copy)]
pub enum Stroke {
    Move(f32, f32),
    Line(f32, f32),
    Curve([f32; 6]),
    Close,
}

pub struct Pen<'a> {
    context: &'a ID2D1DeviceContext,
    letters: &'a Letters,
    contrast: Contrast,
}

impl fmt::Debug for Pen<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Pen").finish_non_exhaustive()
    }
}

impl<'a> Pen<'a> {
    /// Draws on a surface of the compositor, which begins at `offset` in its texture.
    pub fn use_on(
        context: &'a ID2D1DeviceContext,
        letters: &'a Letters,
        surface: &IDXGISurface,
        offset: POINT,
        scale: f32,
        paint: impl FnOnce(&Self) -> Result<()>,
    ) -> Result<()> {
        let properties = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
            ..Default::default()
        };
        // SAFETY: The surface belongs to the device of the context, which lets go of it before this returns.
        unsafe {
            let bitmap = context.CreateBitmapFromDxgiSurface(surface, Some(&properties))?;
            context.SetTarget(&bitmap);
            context.BeginDraw();
            context.SetTransform(&Matrix3x2 {
                m11: scale,
                m12: 0.0,
                m21: 0.0,
                m22: scale,
                m31: offset.x as f32,
                m32: offset.y as f32,
            });
            context.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            context.Clear(None);
            let result = paint(&Self { context, letters, contrast: Contrast::Usual });
            let ended = context.EndDraw(None, None);
            context.SetTarget(None);
            result.and(ended)
        }
    }

    /// The same pen for what lies on glass, where its colors and lines follow the contrast that the user wants.
    pub fn on_glass(&self) -> Self {
        Self { context: self.context, letters: self.letters, contrast: Contrast::current() }
    }

    fn brush(&self, [r, g, b, a]: Paint) -> Result<ID2D1SolidColorBrush> {
        // SAFETY: The color is valid during the call.
        unsafe { self.context.CreateSolidColorBrush(&D2D1_COLOR_F { r, g, b, a }, None) }
    }

    fn rounded(left: f32, top: f32, width: f32, height: f32, radius: f32) -> D2D1_ROUNDED_RECT {
        let rect = D2D_RECT_F { left, top, right: left + width, bottom: top + height };
        D2D1_ROUNDED_RECT { rect, radiusX: radius, radiusY: radius }
    }

    pub fn fill(&self, place: [f32; 4], radius: f32, paint: Paint) -> Result<()> {
        let [left, top, width, height] = place;
        // What is no wider than a line is one.
        let (paint, edge) =
            if width.min(height) < 2.0 { (self.contrast.ink(paint), None) } else { self.contrast.ground(paint) };
        // SAFETY: As above.
        unsafe {
            self.context.FillRoundedRectangle(&Self::rounded(left, top, width, height, radius), &self.brush(paint)?)
        };
        edge.map_or(Ok(()), |edge| self.frame(place, radius, 1.0, edge))
    }

    /// A line inside of the edge.
    pub fn outline(&self, place: [f32; 4], radius: f32, line: f32, paint: Paint) -> Result<()> {
        self.frame(place, radius, self.contrast.line(line), self.contrast.ink(paint))
    }

    /// Shows that the keyboard is here. The dark line can be seen where the ground is bright.
    pub fn ring(&self, [left, top, width, height]: [f32; 4], radius: f32) -> Result<()> {
        let inner = [left + 2.0, top + 2.0, width - 4.0, height - 4.0];
        self.frame(inner, (radius - 2.0).max(0.0), 1.0, self.contrast.ink([0.0, 0.0, 0.0, 0.5]))?;
        self.frame([left, top, width, height], radius, 2.0, white(1.0))
    }

    fn frame(&self, [left, top, width, height]: [f32; 4], radius: f32, line: f32, paint: Paint) -> Result<()> {
        let half = line / 2.0;
        let shape = Self::rounded(left + half, top + half, width - line, height - line, (radius - half).max(0.0));
        // SAFETY: As above.
        unsafe { self.context.DrawRoundedRectangle(&shape, &self.brush(paint)?, line, None) };
        Ok(())
    }

    /// Fills a rectangle and replaces what was there, even by something transparent.
    pub fn cut(&self, [left, top, width, height]: [f32; 4], paint: Paint) -> Result<()> {
        let rect = D2D_RECT_F { left, top, right: left + width, bottom: top + height };
        // SAFETY: As above.
        unsafe {
            self.context.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_COPY);
            self.context.FillRectangle(&rect, &self.brush(paint)?);
            self.context.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_SOURCE_OVER);
        }
        Ok(())
    }

    /// The same for everything right of and below a rounded corner at `inset`, `inset`.
    pub fn cut_corner(&self, inset: f32, radius: f32, paint: Paint) -> Result<()> {
        const FAR: f32 = 4096.0;
        let at = |(along, across): (f32, f32)| Vector2 { x: inset + across * radius, y: inset + along * radius };
        // SAFETY: The sink is closed before the path is used.
        unsafe {
            let factory = self.context.GetFactory()?;
            let path = factory.CreatePathGeometry()?;
            let sink = path.Open()?;
            sink.BeginFigure(at(CORNER[0]), D2D1_FIGURE_BEGIN_FILLED);
            for curve in CORNER[1..].chunks_exact(3) {
                let [point1, point2, point3] = [curve[0], curve[1], curve[2]].map(at);
                sink.AddBezier(&D2D1_BEZIER_SEGMENT { point1, point2, point3 });
            }
            sink.AddLine(Vector2 { x: FAR, y: inset });
            sink.AddLine(Vector2 { x: FAR, y: FAR });
            sink.AddLine(Vector2 { x: inset, y: FAR });
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            sink.Close()?;
            self.context.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_COPY);
            self.context.FillGeometry(&path, &self.brush(paint)?, None);
            self.context.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_SOURCE_OVER);
        }
        Ok(())
    }

    pub fn dot(&self, x: f32, y: f32, radius: f32, paint: Paint) -> Result<()> {
        let paint = self.contrast.spot(paint);
        let ellipse = D2D1_ELLIPSE { point: Vector2 { x, y }, radiusX: radius, radiusY: radius };
        // SAFETY: As above.
        unsafe { self.context.FillEllipse(&ellipse, &self.brush(paint)?) };
        Ok(())
    }

    pub fn line(&self, from: (f32, f32), to: (f32, f32), width: f32, paint: Paint) -> Result<()> {
        let (from, to) = (Vector2 { x: from.0, y: from.1 }, Vector2 { x: to.0, y: to.1 });
        let (width, paint) = (self.contrast.line(width), self.contrast.ink(paint));
        // SAFETY: As above.
        unsafe { self.context.DrawLine(from, to, &self.brush(paint)?, width, None) };
        Ok(())
    }

    /// `origin` is added to every point.
    fn path(&self, strokes: &[Stroke], origin: (f32, f32)) -> Result<ID2D1PathGeometry> {
        let at = |x: f32, y: f32| Vector2 { x: origin.0 + x, y: origin.1 + y };
        // SAFETY: Every figure is ended before the next one begins, and the sink is closed at the end.
        unsafe {
            let path = self.context.GetFactory()?.CreatePathGeometry()?;
            let sink = path.Open()?;
            let mut is_open = false;
            for stroke in strokes {
                match *stroke {
                    Stroke::Move(x, y) => {
                        if is_open {
                            sink.EndFigure(D2D1_FIGURE_END_OPEN);
                        }
                        sink.BeginFigure(at(x, y), D2D1_FIGURE_BEGIN_FILLED);
                        is_open = true;
                    }
                    Stroke::Line(x, y) => sink.AddLine(at(x, y)),
                    Stroke::Curve([x1, y1, x2, y2, x, y]) => {
                        let (point1, point2, point3) = (at(x1, y1), at(x2, y2), at(x, y));
                        sink.AddBezier(&D2D1_BEZIER_SEGMENT { point1, point2, point3 });
                    }
                    Stroke::Close => {
                        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                        is_open = false;
                    }
                }
            }
            if is_open {
                sink.EndFigure(D2D1_FIGURE_END_OPEN);
            }
            sink.Close()?;
            Ok(path)
        }
    }

    /// Follows strokes with a pen that has round ends.
    pub fn trace(&self, strokes: &[Stroke], origin: (f32, f32), width: f32, paint: Paint) -> Result<()> {
        self.follow(strokes, origin, self.contrast.line(width), self.contrast.ink(paint))
    }

    /// The same with the color of what is below, so that something else stands out.
    pub fn trace_ground(&self, strokes: &[Stroke], origin: (f32, f32), width: f32, paint: Paint) -> Result<()> {
        self.follow(strokes, origin, self.contrast.line(width), self.contrast.ground(paint).0)
    }

    fn follow(&self, strokes: &[Stroke], origin: (f32, f32), width: f32, paint: Paint) -> Result<()> {
        let round = D2D1_STROKE_STYLE_PROPERTIES {
            startCap: D2D1_CAP_STYLE_ROUND,
            endCap: D2D1_CAP_STYLE_ROUND,
            dashCap: D2D1_CAP_STYLE_ROUND,
            lineJoin: D2D1_LINE_JOIN_ROUND,
            miterLimit: 10.0,
            ..Default::default()
        };
        // SAFETY: All objects belong to the factory of the context.
        unsafe {
            let style = self.context.GetFactory()?.CreateStrokeStyle(&round, None)?;
            self.context.DrawGeometry(&self.path(strokes, origin)?, &self.brush(paint)?, width, &style);
        }
        Ok(())
    }

    /// An emoji in its own colors, with its middle at a point.
    pub fn stamp(&self, emoji: &str, size: f32, x: f32, y: f32) -> Result<()> {
        let (layout, width, height) = self.letters.lay_out(emoji, Font::Words(size, Weight::Regular))?;
        let origin = Vector2 { x: x - width / 2.0, y: y - height / 2.0 };
        let options = D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT;
        // SAFETY: As above.
        unsafe { self.context.DrawTextLayout(origin, &layout, &self.brush(white(1.0))?, options) };
        Ok(())
    }

    /// Writes from `left` on, with the middle of the line at `middle`. Returns how wide the words are.
    pub fn write(&self, text: &str, font: Font, left: f32, middle: f32, paint: Paint) -> Result<f32> {
        let (layout, width, height) = self.letters.lay_out(text, font)?;
        let (origin, paint) = (Vector2 { x: left, y: middle - height / 2.0 }, self.contrast.ink(paint));
        // SAFETY: As above.
        unsafe { self.context.DrawTextLayout(origin, &layout, &self.brush(paint)?, D2D1_DRAW_TEXT_OPTIONS_NONE) };
        Ok(width)
    }

    /// Writes in as many lines as it takes, from the top left corner on.
    pub fn write_block(&self, text: &str, font: Font, [left, top, width]: [f32; 3], paint: Paint) -> Result<()> {
        let (layout, ..) = self.letters.lay_out_within(text, font, width)?;
        let (origin, paint) = (Vector2 { x: left, y: top }, self.contrast.ink(paint));
        // SAFETY: As above.
        unsafe { self.context.DrawTextLayout(origin, &layout, &self.brush(paint)?, D2D1_DRAW_TEXT_OPTIONS_NONE) };
        Ok(())
    }

    /// Writes with the middle of the words at a point.
    pub fn write_centered(&self, text: &str, font: Font, x: f32, y: f32, paint: Paint) -> Result<()> {
        let (_, width, _) = self.letters.lay_out(text, font)?;
        self.write(text, font, x - width / 2.0, y, paint).map(|_| ())
    }
}
