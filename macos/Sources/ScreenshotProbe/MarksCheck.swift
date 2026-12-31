import CoreGraphics
import Foundation
import ScreenshotCore
import ScreenshotKit
import Canvas

/// Paints the documents of a folder the way the app does, for the other platforms to compare their own pictures with.
struct MarksCheck {
    private static let width = 480, height = 320
    private static let scale: CGFloat = 2

    let folder: URL

    func run() throws {
        let files = try FileManager.default.contentsOfDirectory(at: folder, includingPropertiesForKeys: nil)
        for file in files.filter({ $0.pathExtension == "json" }).sorted(by: { $0.path < $1.path }) {
            let document = try MarkDocument.fromJson(text: String(contentsOf: file, encoding: .utf8))
            guard let background = Self.background() else { throw CocoaError(.fileWriteUnknown) }
            let whole = PixelRect(x: 0, y: 0, width: Self.width, height: Self.height)
            let picture = try MarkPainter.flatten(document, onto: background, region: whole, origin: .zero, scale: Self.scale)
            let png = try picture.read { try PixelCore.png($0) }
            try png.write(to: file.deletingPathExtension().appendingPathExtension("png"))
            print(file.deletingPathExtension().lastPathComponent)
        }
    }

    /// Something like a page with text. `like_macos.rs` has the same.
    private static func background() -> Bitmap? {
        guard let space = CGColorSpace(name: CGColorSpace.sRGB), let bitmap = Bitmap(width: width, height: height, colorSpace: space) else { return nil }
        bitmap.write { bytes, stride in
            for y in 0..<height {
                for x in 0..<width {
                    let row = y / 12, column = x / 4
                    let isInk = row % 2 == 1 && (2..<10).contains(y % 12) && (column * 37 + row * 11) % 7 < 5
                    let paper = [250, UInt8(240 - y * 50 / height), UInt8(235 - x * 60 / width), 255]
                    let pixel = isInk ? [56, 44, 40, 255] : paper
                    for channel in 0..<4 { bytes.storeBytes(of: pixel[channel], toByteOffset: y * stride + x * 4 + channel, as: UInt8.self) }
                }
            }
        }
        return bitmap
    }
}
