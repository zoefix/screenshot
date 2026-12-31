//! Draws shapes and words with Direct2D. Lengths are points.

use std::fmt;

use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BEZIER_SEGMENT, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED,
    D2D1_FIGURE_END_CLOSED, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1, D2D1_DRAW_TEXT_OPTIONS_NONE,
    D2D1_ELLIPSE, D2D1_PRIMITIVE_BLEND_COPY, D2D1_PRIMITIVE_BLEND_SOURCE_OVER, D2D1_ROUNDED_RECT,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, ID2D1DeviceContext, ID2D1SolidColorBrush,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_FEATURE, DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_METRICS,
    DWRITE_TEXT_RANGE, IDWriteFactory, IDWriteTextLayout,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Dxgi::IDXGISurface;
use windows::core::{Result, w};
use windows_numerics::{Matrix3x2, Vector2};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weight {
    Regular,
    Strong,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Font {
    /// The font of the system's interface, with digits that all have the same width.
    Words(f32, Weight),
    /// The symbols of the system.
    Symbols(f32),
}

pub struct Pen<'a> {
    context: &'a ID2D1DeviceContext,
    writing: &'a IDWriteFactory,
}

impl fmt::Debug for Pen<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Pen").finish_non_exhaustive()
    }
}

/// Words in a font, and how much room they take.
pub fn lay_out(writing: &IDWriteFactory, text: &str, font: Font) -> Result<(IDWriteTextLayout, f32, f32)> {
    let units: Vec<u16> = text.encode_utf16().collect();
    // SAFETY: All pointers are valid during the calls.
    unsafe {
        let (family, size, weight) = match font {
            Font::Words(size, Weight::Regular) => (w!("Segoe UI Variable Text"), size, DWRITE_FONT_WEIGHT_NORMAL),
            Font::Words(size, Weight::Strong) => (w!("Segoe UI Variable Text"), size, DWRITE_FONT_WEIGHT_SEMI_BOLD),
            Font::Symbols(size) => (w!("Segoe Fluent Icons"), size, DWRITE_FONT_WEIGHT(400)),
        };
        let format = writing.CreateTextFormat(
            family,
            None,
            weight,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            size,
            w!(""),
        )?;
        let layout = writing.CreateTextLayout(&units, &format, 4096.0, 256.0)?;
        if matches!(font, Font::Words(..)) {
            let typography = writing.CreateTypography()?;
            typography.AddFontFeature(DWRITE_FONT_FEATURE {
                nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES,
                parameter: 1,
            })?;
            layout.SetTypography(&typography, DWRITE_TEXT_RANGE { startPosition: 0, length: units.len() as u32 })?;
        }
        let mut metrics = DWRITE_TEXT_METRICS::default();
        layout.GetMetrics(&mut metrics)?;
        Ok((layout, metrics.widthIncludingTrailingWhitespace, metrics.height))
    }
}

impl<'a> Pen<'a> {
    /// Draws on a surface of the compositor, which begins at `offset` in its texture.
    pub fn use_on(
        context: &'a ID2D1DeviceContext,
        writing: &'a IDWriteFactory,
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
            let result = paint(&Self { context, writing });
            let ended = context.EndDraw(None, None);
            context.SetTarget(None);
            result.and(ended)
        }
    }

    fn brush(&self, [r, g, b, a]: Paint) -> Result<ID2D1SolidColorBrush> {
        // SAFETY: The color is valid during the call.
        unsafe { self.context.CreateSolidColorBrush(&D2D1_COLOR_F { r, g, b, a }, None) }
    }

    fn shape(left: f32, top: f32, width: f32, height: f32, radius: f32) -> D2D1_ROUNDED_RECT {
        let rect = D2D_RECT_F { left, top, right: left + width, bottom: top + height };
        D2D1_ROUNDED_RECT { rect, radiusX: radius, radiusY: radius }
    }

    pub fn fill(&self, [left, top, width, height]: [f32; 4], radius: f32, paint: Paint) -> Result<()> {
        // SAFETY: As above.
        unsafe {
            self.context.FillRoundedRectangle(&Self::shape(left, top, width, height, radius), &self.brush(paint)?)
        };
        Ok(())
    }

    /// A line inside of the edge.
    pub fn outline(&self, [left, top, width, height]: [f32; 4], radius: f32, line: f32, paint: Paint) -> Result<()> {
        let half = line / 2.0;
        let shape = Self::shape(left + half, top + half, width - line, height - line, (radius - half).max(0.0));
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
        let ellipse = D2D1_ELLIPSE { point: Vector2 { x, y }, radiusX: radius, radiusY: radius };
        // SAFETY: As above.
        unsafe { self.context.FillEllipse(&ellipse, &self.brush(paint)?) };
        Ok(())
    }

    pub fn line(&self, from: (f32, f32), to: (f32, f32), width: f32, paint: Paint) -> Result<()> {
        let (from, to) = (Vector2 { x: from.0, y: from.1 }, Vector2 { x: to.0, y: to.1 });
        // SAFETY: As above.
        unsafe { self.context.DrawLine(from, to, &self.brush(paint)?, width, None) };
        Ok(())
    }

    /// Writes from `left` on, with the middle of the line at `middle`. Returns how wide the words are.
    pub fn write(&self, text: &str, font: Font, left: f32, middle: f32, paint: Paint) -> Result<f32> {
        let (layout, width, height) = lay_out(self.writing, text, font)?;
        let origin = Vector2 { x: left, y: middle - height / 2.0 };
        // SAFETY: As above.
        unsafe { self.context.DrawTextLayout(origin, &layout, &self.brush(paint)?, D2D1_DRAW_TEXT_OPTIONS_NONE) };
        Ok(width)
    }

    /// Writes with the middle of the words at a point.
    pub fn write_centered(&self, text: &str, font: Font, x: f32, y: f32, paint: Paint) -> Result<()> {
        let (_, width, _) = lay_out(self.writing, text, font)?;
        self.write(text, font, x - width / 2.0, y, paint).map(|_| ())
    }
}
