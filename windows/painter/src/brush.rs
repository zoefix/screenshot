//! Turns the actions of the model into calls of Direct2D. Everything is in pixels here.

use screenshot_model::{MarkAlignment, MarkArea, MarkCommand, MarkPath, MarkPoint, MarkStep, MarkVeil};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D1_BEZIER_SEGMENT, D2D1_BLEND_MODE_MULTIPLY, D2D1_COLOR_F, D2D1_COMPOSITE_MODE_SOURCE_COPY,
    D2D1_COMPOSITE_MODE_SOURCE_OVER, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN,
    D2D1_FILL_MODE_ALTERNATE, D2D1_FILL_MODE_WINDING,
};
use windows::Win32::Graphics::Direct2D::{
    CLSID_D2D1Blend, CLSID_D2D1Shadow, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_BITMAP_OPTIONS_NONE,
    D2D1_BLEND_PROP_MODE, D2D1_CAP_STYLE_FLAT, D2D1_CAP_STYLE_ROUND, D2D1_COMBINE_MODE_EXCLUDE,
    D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, D2D1_ELLIPSE, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
    D2D1_INTERPOLATION_MODE_LINEAR, D2D1_LAYER_OPTIONS1_NONE, D2D1_LAYER_PARAMETERS1, D2D1_LINE_JOIN_ROUND,
    D2D1_PROPERTY_TYPE_ENUM, D2D1_PROPERTY_TYPE_FLOAT, D2D1_PROPERTY_TYPE_VECTOR4, D2D1_SHADOW_OPTIMIZATION_QUALITY,
    D2D1_SHADOW_PROP_BLUR_STANDARD_DEVIATION, D2D1_SHADOW_PROP_COLOR, D2D1_SHADOW_PROP_OPTIMIZATION,
    D2D1_STROKE_STYLE_PROPERTIES, ID2D1DeviceContext, ID2D1Geometry, ID2D1Image, ID2D1PathGeometry,
    ID2D1SolidColorBrush,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::core::{Interface, Result, w};
use windows_numerics::{Matrix3x2, Vector2};

use crate::Lens;
use crate::easel::{Easel, bitmap, image};

/// The shadow under marks, the same on every platform. Lengths are points.
const SHADOW_SIGMA: f64 = 2.5;
const SHADOW_OFFSET: f64 = 1.5;
const SHADOW_OPACITY: f32 = 0.28;

pub(crate) struct Brush<'a> {
    easel: &'a Easel,
    context: &'a ID2D1DeviceContext,
    origin: (f64, f64),
    scale: f64,
    lenses: &'a [Lens],
}

impl<'a> Brush<'a> {
    pub(crate) fn new(
        easel: &'a Easel,
        context: &'a ID2D1DeviceContext,
        origin: (f64, f64),
        scale: f64,
        lenses: &'a [Lens],
    ) -> Self {
        Self { easel, context, origin, scale, lenses }
    }

    pub(crate) fn paint(&self, commands: &[MarkCommand]) -> Result<()> {
        commands.iter().try_for_each(|command| match command {
            MarkCommand::Fill { path, color, opacity, multiply, shadow } => self.compose(*multiply, *shadow, || {
                let (path, ink) = (self.path(path)?, self.ink(*color, *opacity)?);
                // SAFETY: Both belong to this context.
                unsafe { self.context.FillGeometry(&path, &ink, None) };
                Ok(())
            }),
            MarkCommand::Stroke { path, color, opacity, width, round, multiply, shadow } => {
                self.compose(*multiply, *shadow, || self.stroke(path, *color, *opacity, *width, *round))
            }
            MarkCommand::Text { area, text, size, color, alignment, shadow } => {
                self.compose(false, *shadow, || self.write(*area, text, *size, *color, *alignment))
            }
            MarkCommand::Magnify { from, to } => self.magnify(*from, *to),
            // These were done before anything was painted.
            MarkCommand::Redact { .. } => Ok(()),
        })
    }

    /// Everything gets darker but the holes, which may overlap.
    pub(crate) fn darken(&self, veil: &MarkVeil) -> Result<()> {
        // SAFETY: All objects belong to the same factory.
        unsafe {
            let size = self.context.GetSize();
            let all = D2D_RECT_F { left: 0.0, top: 0.0, right: size.width, bottom: size.height };
            let all = self.easel.factory.CreateRectangleGeometry(&all)?;
            let rest: ID2D1PathGeometry = self.easel.factory.CreatePathGeometry()?.cast()?;
            let sink = rest.Open()?;
            let holes = self.path(&veil.holes)?;
            all.CombineWithGeometry(&holes, D2D1_COMBINE_MODE_EXCLUDE, None, 0.05, &sink)?;
            sink.Close()?;
            self.context.FillGeometry(&rest, &self.ink(0, veil.opacity)?, None);
        }
        Ok(())
    }

    fn at(&self, point: MarkPoint) -> Vector2 {
        let along = |value: f64, origin: f64| ((value - origin) * self.scale) as f32;
        Vector2 { x: along(point.x, self.origin.0), y: along(point.y, self.origin.1) }
    }

    fn rect(&self, area: MarkArea) -> D2D_RECT_F {
        let from = self.at(MarkPoint { x: area.x, y: area.y });
        let to = self.at(MarkPoint { x: area.x + area.width, y: area.y + area.height });
        D2D_RECT_F { left: from.x, top: from.y, right: to.x, bottom: to.y }
    }

    fn ink(&self, color: u32, opacity: f64) -> Result<ID2D1SolidColorBrush> {
        let [_, r, g, b] = color.to_be_bytes().map(|part| f32::from(part) / 255.0);
        // SAFETY: The color is valid during the call.
        unsafe { self.context.CreateSolidColorBrush(&D2D1_COLOR_F { r, g, b, a: opacity as f32 }, None) }
    }

    fn path(&self, path: &MarkPath) -> Result<ID2D1Geometry> {
        // SAFETY: Every figure is ended before the next one begins, and the sink is closed at the end.
        unsafe {
            let geometry = self.easel.factory.CreatePathGeometry()?;
            let sink = geometry.Open()?;
            sink.SetFillMode(if path.even_odd { D2D1_FILL_MODE_ALTERNATE } else { D2D1_FILL_MODE_WINDING });
            let mut is_open = false;
            for step in &path.steps {
                match *step {
                    MarkStep::Move { to } => {
                        if is_open {
                            sink.EndFigure(D2D1_FIGURE_END_OPEN);
                        }
                        sink.BeginFigure(self.at(to), D2D1_FIGURE_BEGIN_FILLED);
                        is_open = true;
                    }
                    MarkStep::Line { to } => sink.AddLine(self.at(to)),
                    MarkStep::Curve { control1, control2, to } => {
                        let [point1, point2, point3] = [control1, control2, to].map(|point| self.at(point));
                        sink.AddBezier(&D2D1_BEZIER_SEGMENT { point1, point2, point3 });
                    }
                    MarkStep::Close => {
                        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                        is_open = false;
                    }
                }
            }
            if is_open {
                sink.EndFigure(D2D1_FIGURE_END_OPEN);
            }
            sink.Close()?;
            geometry.cast()
        }
    }

    fn stroke(&self, path: &MarkPath, color: u32, opacity: f64, width: f64, is_round: bool) -> Result<()> {
        let cap = if is_round { D2D1_CAP_STYLE_ROUND } else { D2D1_CAP_STYLE_FLAT };
        let properties = D2D1_STROKE_STYLE_PROPERTIES {
            startCap: cap,
            endCap: cap,
            dashCap: cap,
            lineJoin: D2D1_LINE_JOIN_ROUND,
            miterLimit: 10.0,
            ..Default::default()
        };
        let (path, ink) = (self.path(path)?, self.ink(color, opacity)?);
        // SAFETY: All objects belong to the same factory or context.
        unsafe {
            let style = self.easel.factory.cast::<windows::Win32::Graphics::Direct2D::ID2D1Factory>()?;
            let style = style.CreateStrokeStyle(&properties, None)?;
            self.context.DrawGeometry(&path, &ink, (width * self.scale) as f32, &style);
        }
        Ok(())
    }

    fn write(&self, area: MarkArea, text: &str, size: f64, color: u32, alignment: MarkAlignment) -> Result<()> {
        let units: Vec<u16> = text.encode_utf16().collect();
        let place = self.rect(area);
        let ink = self.ink(color, 1.0)?;
        // SAFETY: All pointers are valid during the calls.
        unsafe {
            let format = self.easel.writing.CreateTextFormat(
                w!("Segoe UI Variable Text"),
                None,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                (size * self.scale) as f32,
                w!(""),
            )?;
            format.SetTextAlignment(match alignment {
                MarkAlignment::Leading => DWRITE_TEXT_ALIGNMENT_LEADING,
                MarkAlignment::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                MarkAlignment::Trailing => DWRITE_TEXT_ALIGNMENT_TRAILING,
            })?;
            // Lines break only where the user has broken them.
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            let (width, height) = (place.right - place.left, place.bottom - place.top);
            let layout = self.easel.writing.CreateTextLayout(&units, &format, width, height)?;
            let origin = Vector2 { x: place.left, y: place.top };
            self.context.DrawTextLayout(origin, &layout, &ink, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
        }
        Ok(())
    }

    fn magnify(&self, from: MarkArea, to: MarkArea) -> Result<()> {
        let Some(lens) = self.lenses.iter().find(|lens| lens.from == from) else { return Ok(()) };
        let (from, to) = (self.rect(from), self.rect(to));
        let zoom = (to.right - to.left) / (from.right - from.left).max(0.001);
        let region = lens.region;
        let left = to.left + (region.left as f32 - from.left) * zoom;
        let top = to.top + (region.top as f32 - from.top) * zoom;
        let target = D2D_RECT_F {
            left,
            top,
            right: left + region.width as f32 * zoom,
            bottom: top + region.height as f32 * zoom,
        };
        let ellipse = D2D1_ELLIPSE {
            point: Vector2 { x: (to.left + to.right) / 2.0, y: (to.top + to.bottom) / 2.0 },
            radiusX: (to.right - to.left) / 2.0,
            radiusY: (to.bottom - to.top) / 2.0,
        };
        // SAFETY: The layer is popped again, and everything in it lives until then.
        unsafe {
            let picture = image(self.context, &lens.picture)?;
            let mask: ID2D1Geometry = self.easel.factory.CreateEllipseGeometry(&ellipse)?.cast()?;
            let everywhere = D2D_RECT_F { left: f32::MIN, top: f32::MIN, right: f32::MAX, bottom: f32::MAX };
            let layer = D2D1_LAYER_PARAMETERS1 {
                contentBounds: everywhere,
                geometricMask: std::mem::ManuallyDrop::new(Some(mask)),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: Matrix3x2::identity(),
                opacity: 1.0,
                layerOptions: D2D1_LAYER_OPTIONS1_NONE,
                ..Default::default()
            };
            self.context.PushLayer(&layer, None);
            let quality = D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC;
            self.context.DrawBitmap(&picture, Some(&target), 1.0, quality, None, None);
            self.context.PopLayer();
            drop(std::mem::ManuallyDrop::into_inner(layer.geometricMask));
        }
        Ok(())
    }

    /// Draws right away, or on a sheet of its own when it needs a shadow or darkens what is below it.
    fn compose(&self, multiplies: bool, has_shadow: bool, draw: impl FnOnce() -> Result<()>) -> Result<()> {
        if !multiplies && !has_shadow {
            return draw();
        }
        // SAFETY: The old target comes back whatever happens, and all images belong to this context.
        unsafe {
            let target = self.context.GetTarget()?;
            let sheet = self.context.CreateCommandList()?;
            self.context.SetTarget(&sheet);
            let result = draw();
            self.context.SetTarget(&target);
            result?;
            sheet.Close()?;
            let sheet: ID2D1Image = sheet.cast()?;
            if has_shadow {
                self.cast_shadow(&sheet)?;
            }
            if multiplies {
                self.multiply(&sheet)
            } else {
                let linear = D2D1_INTERPOLATION_MODE_LINEAR;
                self.context.DrawImage(&sheet, None, None, linear, D2D1_COMPOSITE_MODE_SOURCE_OVER);
                Ok(())
            }
        }
    }

    fn cast_shadow(&self, sheet: &ID2D1Image) -> Result<()> {
        let sigma = (SHADOW_SIGMA * self.scale) as f32;
        let color = [0.0_f32, 0.0, 0.0, SHADOW_OPACITY];
        let offset = Vector2 { x: 0.0, y: (SHADOW_OFFSET * self.scale) as f32 };
        // SAFETY: Each value has the type that the property asks for.
        unsafe {
            let shadow = self.context.CreateEffect(&CLSID_D2D1Shadow)?;
            shadow.SetInput(0, sheet, true);
            let bytes: Vec<u8> = color.iter().flat_map(|part| part.to_ne_bytes()).collect();
            shadow.SetValue(
                D2D1_SHADOW_PROP_BLUR_STANDARD_DEVIATION.0 as u32,
                D2D1_PROPERTY_TYPE_FLOAT,
                &sigma.to_ne_bytes(),
            )?;
            shadow.SetValue(D2D1_SHADOW_PROP_COLOR.0 as u32, D2D1_PROPERTY_TYPE_VECTOR4, &bytes)?;
            let quality = D2D1_SHADOW_OPTIMIZATION_QUALITY.0.to_ne_bytes();
            shadow.SetValue(D2D1_SHADOW_PROP_OPTIMIZATION.0 as u32, D2D1_PROPERTY_TYPE_ENUM, &quality)?;
            let linear = D2D1_INTERPOLATION_MODE_LINEAR;
            self.context.DrawImage(&shadow.GetOutput()?, Some(&offset), None, linear, D2D1_COMPOSITE_MODE_SOURCE_OVER);
        }
        Ok(())
    }

    fn multiply(&self, sheet: &ID2D1Image) -> Result<()> {
        // SAFETY: As above.
        unsafe {
            let below = bitmap(self.context, self.context.GetPixelSize(), None, D2D1_BITMAP_OPTIONS_NONE)?;
            below.CopyFromRenderTarget(None, self.context, None)?;
            let blend = self.context.CreateEffect(&CLSID_D2D1Blend)?;
            blend.SetInput(0, &below, true);
            blend.SetInput(1, sheet, true);
            let mode = D2D1_BLEND_MODE_MULTIPLY.0.to_ne_bytes();
            blend.SetValue(D2D1_BLEND_PROP_MODE.0 as u32, D2D1_PROPERTY_TYPE_ENUM, &mode)?;
            let linear = D2D1_INTERPOLATION_MODE_LINEAR;
            self.context.DrawImage(&blend.GetOutput()?, None, None, linear, D2D1_COMPOSITE_MODE_SOURCE_COPY);
        }
        Ok(())
    }
}
