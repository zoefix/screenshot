import CoreGraphics
import CoreText
import Foundation
import ScreenshotKit

/// Small pictures with text. The system has a model for every kind of writing, and gets it ready when it sees that
/// writing for the first time. Something that only looks like it is enough: the upper half of Chinese characters at the
/// edge of a picture is taken for Hindi.
enum Sample {
    private static let sentences: KeyValuePairs = [
        "Hant": "螢幕截圖留在這台電腦", "Hans": "屏幕截图留在这台电脑", "Jpan": "スクリーンショットを保存",
        "Kore": "스크린샷을 저장합니다", "Arab": "تم حفظ لقطة الشاشة على هذا الجهاز", "Deva": "यह एक स्क्रीनशॉट है",
        "Thai": "บันทึกภาพหน้าจอแล้ว",
    ]

    /// The first one is about what the user reads every day. Several kinds of writing in one picture would not do:
    /// Vision leaves some of them out.
    static func texts(for languages: [String]) -> [[String]] {
        let scripts = languages.compactMap { Locale.Language(identifier: $0).script?.identifier }
        let own = scripts.compactMap { script in sentences.first { $0.key == script } }.first
        let others = sentences.filter { $0.key != own?.key }.map { [$0.value] }
        return [["Screenshot"] + [own?.value].compactMap(\.self)] + others
    }

    static func picture(of lines: [String]) -> Bitmap? {
        guard let sRGB = CGColorSpace(name: CGColorSpace.sRGB),
              let picture = Bitmap(width: 720, height: 200, colorSpace: sRGB) else { return nil }
        let isDrawn = picture.write { bytes, stride in
            guard let context = CGContext(
                data: bytes, width: picture.width, height: picture.height, bitsPerComponent: 8, bytesPerRow: stride,
                space: sRGB, bitmapInfo: Bitmap.info.rawValue) else { return false }
            context.setFillColor(CGColor(srgbRed: 1, green: 1, blue: 1, alpha: 1))
            context.fill(CGRect(origin: .zero, size: picture.size))
            guard let font = CTFontCreateUIFontForLanguage(.system, 40, nil) else { return false }
            for (index, text) in lines.enumerated() {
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
