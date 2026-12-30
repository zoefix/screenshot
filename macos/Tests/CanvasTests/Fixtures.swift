import AppKit
import ScreenshotCore
import ScreenshotKit
import Testing
@testable import Canvas

/// White, 200 by 150 points at two pixels per point, with black stripes in the lower half.
func page() -> Bitmap {
    let bitmap = Bitmap(width: 400, height: 300, colorSpace: CGColorSpace(name: CGColorSpace.sRGB)!)!
    bitmap.write { bytes, stride in
        for y in 0..<300 {
            let row = (bytes + y * stride).assumingMemoryBound(to: UInt32.self)
            for x in 0..<400 { row[x] = y >= 150 && (x / 3) % 2 == 0 ? 0xFF00_0000 : 0xFFFF_FFFF }
        }
    }
    return bitmap
}

extension Bitmap {
    /// 0xRRGGBB at a point of the page.
    func color(_ x: CGFloat, _ y: CGFloat) -> UInt32 {
        let color = color(x: Int(x * 2), y: Int(y * 2))!
        return UInt32(color.red) << 16 | UInt32(color.green) << 8 | UInt32(color.blue)
    }
}

func flattened(_ document: MarkDocument, origin: CGPoint = .zero) throws -> Bitmap {
    try MarkPainter.flatten(document, onto: page(), region: PixelRect(x: 0, y: 0, width: 400, height: 300), origin: origin, scale: 2)
}

/// Preferences that vanish with the test.
final class TemporaryPreferences {
    let preferences: Preferences
    private let suite = "screenshot-tests-" + UUID().uuidString

    init() { preferences = Preferences(suite: suite) }
    isolated deinit { UserDefaults.standard.removePersistentDomain(forName: suite) }
}

extension MarkController {
    func draw(from start: CGPoint, to end: CGPoint, proportional: Bool = false) {
        #expect(pointerDown(at: start))
        for step in 1...8 {
            let part = CGFloat(step) / 8
            pointerDragged(
                to: CGPoint(x: start.x + (end.x - start.x) * part, y: start.y + (end.y - start.y) * part), proportional: proportional,
                fromCenter: false)
        }
        pointerUp()
    }

    func click(_ point: CGPoint, clicks: Int = 1) {
        _ = pointerDown(at: point, clicks: clicks)
        pointerUp()
    }
}
