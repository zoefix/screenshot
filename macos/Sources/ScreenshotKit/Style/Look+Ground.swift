import CoreGraphics
import Foundation
import ScreenshotCore

/// What it looks like where something is to be written, just as the core is going to paint it.
extension Look {
    /// How many places of an area are looked at, because it may lie on a photo.
    private static let columns = 16, rows = 4

    /// What is behind an area below the image, on average: red, green and blue from 0 to 1. The area and the canvas are in pixels.
    func ground(behind area: PixelRect, on canvas: (width: Int, height: Int)) -> SIMD3<Double> {
        // Counted from the middle of the canvas.
        let left = Double(area.x) - Double(canvas.width) / 2, top = Double(area.y) - Double(canvas.height) / 2
        let across = Double(area.width) / Double(Self.columns), down = Double(area.height) / Double(Self.rows)
        var sum = SIMD3<Double>.zero
        for row in 0..<Self.rows {
            for column in 0..<Self.columns {
                sum += color(x: left + (Double(column) + 0.5) * across, y: top + (Double(row) + 0.5) * down, on: canvas)
            }
        }
        let middle = Double(area.y) + Double(area.height) / 2
        let distance = (middle - Double(canvas.height)) / scale + paddingBottom
        let light = (1 - shade(below: distance)) / Double(Self.rows * Self.columns)
        return sum * light
    }

    private func color(x: Double, y: Double, on canvas: (width: Int, height: Int)) -> SIMD3<Double> {
        let width = Double(canvas.width), height = Double(canvas.height)
        if let backdrop {
            // It covers the canvas.
            let step = min(Double(backdrop.width) / width, Double(backdrop.height) / height)
            return backdrop.color(x: Double(backdrop.width) / 2 + x * step, y: Double(backdrop.height) / 2 + y * step)
        }
        guard let first = stops.first, let last = stops.last else { return SIMD3(repeating: 1) }
        // The first and the last color meet corners of the canvas.
        let angle = gradientAngle * .pi / 180, across = cos(angle), down = sin(angle)
        let length = max(width * abs(across) + height * abs(down), 1)
        let place = 0.5 + (x * across + y * down) / length
        guard let next = stops.firstIndex(where: { $0.position > place }) else { return last.color }
        guard next > 0 else { return first.color }
        let before = stops[next - 1], after = stops[next]
        let part = (place - before.position) / (after.position - before.position)
        return before.color + (after.color - before.color) * part
    }

    /// How dark the shadow is so many points below the image, away from its corners. That is the end of a blurred edge.
    private func shade(below distance: Double) -> Double {
        guard shadowOpacity > 0 else { return 0 }
        let spread = max(shadowSigma, 0.01) * 2.0.squareRoot()
        return shadowOpacity * erfc((distance - shadowOffsetY) / spread) / 2
    }
}

private extension ColorStop {
    var color: SIMD3<Double> { SIMD3<Double>(Double(red), Double(green), Double(blue)) / 255 }
}

private extension PixelImage {
    /// Of the pixel at this place, or of the nearest one.
    func color(x: Double, y: Double) -> SIMD3<Double> {
        let column = Int(x).clamped(to: 0...(width - 1)), row = Int(y).clamped(to: 0...(height - 1))
        let pixel = (data + row * stride + column * 4).assumingMemoryBound(to: UInt8.self)
        return SIMD3<Double>(Double(pixel[2]), Double(pixel[1]), Double(pixel[0])) / 255
    }
}
