import CoreGraphics
import CoreText
import Foundation
import ScreenshotKit

/// A small picture with text, in Latin letters and in those of the first language that has others.
enum Sample {
    private static let words = [
        "Hant": "螢幕截圖", "Hans": "屏幕截图", "Jpan": "スクリーンショット", "Kore": "스크린샷",
        "Cyrl": "Снимок экрана", "Arab": "لقطة شاشة", "Thai": "ภาพหน้าจอ",
    ]

    static func picture(for languages: [String]) -> Bitmap? {
        let scripts = languages.compactMap { Locale.Language(identifier: $0).script?.identifier }
        let own = scripts.compactMap { words[$0] }.prefix(1)
        guard let sRGB = CGColorSpace(name: CGColorSpace.sRGB),
              let picture = Bitmap(width: 480, height: 200, colorSpace: sRGB) else { return nil }
        let isDrawn = picture.write { bytes, stride in
            guard let context = CGContext(
                data: bytes, width: picture.width, height: picture.height, bitsPerComponent: 8, bytesPerRow: stride,
                space: sRGB, bitmapInfo: Bitmap.info.rawValue) else { return false }
            context.setFillColor(CGColor(srgbRed: 1, green: 1, blue: 1, alpha: 1))
            context.fill(CGRect(origin: .zero, size: picture.size))
            guard let font = CTFontCreateUIFontForLanguage(.system, 40, nil) else { return false }
            for (index, text) in (["Screenshot"] + own).enumerated() {
                let attributes = [kCTFontAttributeName: font] as CFDictionary
                guard let line = CFAttributedStringCreate(nil, text as CFString, attributes) else { return false }
                context.textPosition = CGPoint(x: 40, y: 130 - 80 * index)
                CTLineDraw(CTLineCreateWithAttributedString(line), context)
            }
            context.flush()
            return true
        }
        return isDrawn ? picture : nil
    }
}
