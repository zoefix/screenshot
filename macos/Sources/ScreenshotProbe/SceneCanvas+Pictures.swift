import CoreGraphics
import Foundation
import ImageIO
import ScreenshotKit
import UniformTypeIdentifiers
@testable import ReaderKit

extension SceneCanvas {
    /// The picture of a scene and what is on it. The canvas is gone afterwards, because it would count as memory in what is measured.
    static func draw(
        _ scene: TranslationScene, _ way: TranslationWay, hasText: Bool
    ) throws -> (picture: Bitmap, known: [TranslationScene.Known], phrases: [Phrase]) {
        guard let canvas = SceneCanvas(scene.size, way: way, hasText: hasText) else { throw ReaderError.failed }
        scene.draw(canvas)
        guard let picture = canvas.picture() else { throw ReaderError.failed }
        return (picture, canvas.known, canvas.phrases)
    }

    /// Writes both pictures next to each other.
    static func write(_ before: Bitmap, _ after: Bitmap, to file: URL) throws {
        let gap = 40, size = CGSize(width: 2 * before.width + gap, height: before.height)
        let context = CGContext(
            data: nil, width: Int(size.width), height: Int(size.height), bitsPerComponent: 8, bytesPerRow: 0, space: before.colorSpace,
            bitmapInfo: Bitmap.info.rawValue)
        guard let context, let left = before.image(), let right = after.image() else { throw ReaderError.failed }
        context.setFillColor(CGColor(gray: 0.5, alpha: 1))
        context.fill(CGRect(origin: .zero, size: size))
        context.draw(left, in: CGRect(origin: .zero, size: before.size))
        context.draw(right, in: CGRect(origin: CGPoint(x: before.width + gap, y: 0), size: before.size))
        guard let image = context.makeImage(),
              let destination = CGImageDestinationCreateWithURL(file as CFURL, UTType.png.identifier as CFString, 1, nil)
        else { throw ReaderError.failed }
        CGImageDestinationAddImage(destination, image, nil)
        guard CGImageDestinationFinalize(destination) else { throw ReaderError.failed }
    }
}
