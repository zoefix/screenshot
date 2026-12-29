import AppKit
import ScreenshotCore
import ScreenshotKit

/// Paints marks into an image for good. What a redaction covers is gone afterwards.
public nonisolated enum MarkPainter {
    public enum Failure: Error { case memory }

    /// `origin` is the top left corner of the region in the coordinates of the document, `scale` its pixels per point.
    public static func flatten(
        _ document: MarkDocument, onto image: Bitmap, region: PixelRect, origin: CGPoint, scale: CGFloat
    ) throws -> Bitmap {
        guard let result = image.copy(region) else { throw Failure.memory }
        let marks = document.marks(), veil = document.veil()
        let background = MarkBackground(bitmap: result, origin: origin, scale: scale)
        for command in marks.filter({ $0.level == .redaction }).flatMap(\.commands) {
            if case .redact(let area, let mode, let strength, let seed, let color) = command {
                try redact(background, area.rect, Redaction(mode, strength: strength, scale: scale, seed: seed, color: color))
            }
        }
        try result.write { bytes, stride in
            guard let context = CGContext(
                data: bytes, width: result.width, height: result.height, bitsPerComponent: 8, bytesPerRow: stride,
                space: result.colorSpace, bitmapInfo: Bitmap.info.rawValue) else { throw Failure.memory }
            context.translateBy(x: 0, y: CGFloat(result.height))
            context.scaleBy(x: scale, y: -scale)
            context.translateBy(x: -origin.x, y: -origin.y)
            context.setLineJoin(.round)
            context.interpolationQuality = .high
            let brush = Brush(context: context, scale: scale, background: background)
            marks.filter { $0.level == .highlight }.forEach { brush.paint($0.commands) }
            if let veil { brush.darken(background.frame, veil) }
            marks.filter { $0.level == .normal }.forEach { brush.paint($0.commands) }
            context.flush()
        }
        return result
    }

    static func redact(_ background: MarkBackground, _ area: CGRect, _ redaction: Redaction) throws {
        guard let pixels = background.pixels(of: area) else { return }
        let bitmap = background.bitmap
        try bitmap.write { bytes, stride in
            try PixelCore.redact(bytes, width: bitmap.width, height: bitmap.height, stride: stride, area: pixels, redaction)
        }
    }
}

nonisolated extension Redaction {
    init(_ mode: MarkRedaction, strength: Double, scale: CGFloat, seed: UInt64, color: UInt32) {
        let kind: Mode = switch mode {
        case .pixelate: .pixelate
        case .blur: .blur
        case .solid: .fill
        }
        self.init(mode: kind, strength: strength, scale: scale, seed: seed, color: color)
    }
}

nonisolated extension MarkVeil {
    /// Everything but the holes, which may overlap.
    func path(in area: CGRect) -> CGPath { CGPath(rect: area, transform: nil).subtracting(holes.cgPath, using: .winding) }
}

/// Turns commands into calls of Core Graphics. The context is in the coordinates of the document, y growing down.
private nonisolated struct Brush {
    let context: CGContext
    let scale: CGFloat
    let background: MarkBackground

    func paint(_ commands: [MarkCommand]) { commands.forEach(paint) }

    func darken(_ area: CGRect, _ veil: MarkVeil) {
        context.setFillColor(CGColor(gray: 0, alpha: veil.opacity))
        context.addPath(veil.path(in: area))
        context.fillPath()
    }

    private func paint(_ command: MarkCommand) {
        context.saveGState()
        defer { context.restoreGState() }
        switch command {
        case .fill(let path, let color, let opacity, let multiply, let shadow):
            prepare(multiply, shadow)
            context.setFillColor(.mark(color, opacity: opacity))
            context.addPath(path.cgPath)
            context.fillPath(using: path.evenOdd ? .evenOdd : .winding)
        case .stroke(let path, let color, let opacity, let width, let round, let multiply, let shadow):
            prepare(multiply, shadow)
            context.setStrokeColor(.mark(color, opacity: opacity))
            context.setLineWidth(width)
            context.setLineCap(round ? .round : .butt)
            context.addPath(path.cgPath)
            context.strokePath()
        case .text(let area, let text, let size, let color, let alignment, let shadow):
            prepare(false, shadow)
            NSGraphicsContext.saveGraphicsState()
            NSGraphicsContext.current = NSGraphicsContext(cgContext: context, flipped: true)
            TextDrawing.draw(text, in: area.rect, size: size, color: color, alignment: alignment)
            NSGraphicsContext.restoreGraphicsState()
        case .magnify(let from, let to): magnify(from.rect, to.rect)
        case .redact: break
        }
    }

    private func prepare(_ multiply: Bool, _ shadow: Bool) {
        if multiply { context.setBlendMode(.multiply) }
        // Core Graphics measures shadows in pixels with y growing up, and twice as wide as Core Animation does.
        if shadow {
            context.setShadow(
                offset: CGSize(width: 0, height: -MarkShadow.offset * scale), blur: 2 * MarkShadow.sigma * scale,
                color: CGColor(gray: 0, alpha: MarkShadow.opacity))
        }
    }

    /// Enlarges what has been painted so far, so a lens above a redaction shows the redaction.
    private func magnify(_ from: CGRect, _ to: CGRect) {
        context.flush()
        guard let pixels = background.pixels(of: from), let image = background.bitmap.copy(pixels)?.image() else { return }
        let seen = background.area(of: pixels), zoom = to.width / max(from.width, 0.001)
        let target = CGRect(
            x: to.minX + (seen.minX - from.minX) * zoom, y: to.minY + (seen.minY - from.minY) * zoom, width: seen.width * zoom,
            height: seen.height * zoom)
        context.addEllipse(in: to)
        context.clip()
        context.translateBy(x: target.minX, y: target.maxY)
        context.scaleBy(x: 1, y: -1)
        context.draw(image, in: CGRect(origin: .zero, size: target.size))
    }
}
