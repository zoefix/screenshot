import AppKit
import ScreenshotCore
import ScreenshotKit
@testable import ScreenshotAgent

/// The made-up screen in Chinese: what would be read from a part of it, and what would be written over that. Nothing here
/// asks the system or anybody else.
struct StageTranslation {
    private struct Text {
        let original: String
        let translation: String
        let place: CGPoint
        let size: CGFloat
        var weight = NSFont.Weight.regular
        let color: UInt32
        var background: UInt32 = 0xFFFFFF
        var kind = TextBlock.Kind.paragraph
        /// Of the button that it stands in.
        var middle: CGFloat?

        var font: NSFont { .systemFont(ofSize: size, weight: weight) }
        /// Where the original is, in desktop points.
        var area: CGRect { CGRect(origin: place, size: (original as NSString).size(withAttributes: [.font: font])) }
        var words: NSAttributedString {
            let ink = NSAttributedString.Key(kCTForegroundColorAttributeName as String)
            let language = NSAttributedString.Key(kCTLanguageAttributeName as String)
            return NSAttributedString(string: translation, attributes: [.font: font, ink: Self.color(color).cgColor, language: "zh-Hant"])
        }

        /// Where the letters of the translation begin, on their baseline.
        var start: CGPoint {
            CGPoint(x: middle.map { $0 - words.size().width / 2 } ?? place.x, y: place.y + font.ascender)
        }

        /// Everything that changes, in whole points.
        var patch: CGRect {
            let letters = CGRect(x: start.x, y: start.y - size, width: words.size().width, height: 1.25 * size)
            return area.union(letters).insetBy(dx: -2, dy: -1).integral
        }

        static func color(_ hex: UInt32) -> NSColor {
            NSColor(srgbRed: CGFloat(hex >> 16 & 0xFF) / 255, green: CGFloat(hex >> 8 & 0xFF) / 255, blue: CGFloat(hex & 0xFF) / 255, alpha: 1)
        }
    }

    private static let texts: [Text] = [
        Text(
            original: "Getting started with Aurora", translation: "開始使用 Aurora", place: CGPoint(x: 300, y: 196), size: 30, weight: .bold,
            color: 0x1C1E26, kind: .heading),
        Text(
            original: "Set up your workspace in three steps. No account required.", translation: "三個步驟設定好你的工作區，不需要註冊帳號。",
            place: CGPoint(x: 300, y: 240), size: 15, color: 0x6B707F),
        step(0, "Install the command line tools", "安裝命令列工具"),
        note(0, "Works on every Mac. The download is about 12 MB.", "每一台 Mac 都能用，下載大小約 12 MB。"),
        step(1, "Connect a project", "連接專案"),
        note(1, "Point Aurora at any folder. It rebuilds only what you touched.", "把 Aurora 指向任何資料夾，只重新建置你改過的部分。"),
        step(2, "Share a preview", "分享預覽"),
        note(2, "Every build gets a private link that expires after 24 hours.", "每次建置都會產生一個私人連結，24 小時後失效。"),
        Text(
            original: "Create project", translation: "建立專案", place: CGPoint(x: 326, y: 571), size: 14, weight: .semibold, color: 0xFFFFFF,
            background: 0x3860EC, kind: .button, middle: StageScene.button.midX),
        Text(
            original: "Read the docs", translation: "閱讀文件", place: CGPoint(x: 491, y: 571), size: 14, weight: .medium, color: 0x3860EC,
            background: 0xEBEFFD, kind: .button, middle: 536),
        Text(
            original: "Build time", translation: "建置時間", place: CGPoint(x: 824, y: 212), size: 15, weight: .semibold, color: 0x1C1E26,
            background: 0xF6F7FB, kind: .heading),
        Text(original: "Last 7 days", translation: "最近 7 天", place: CGPoint(x: 824, y: 234), size: 12, color: 0x6B707F, background: 0xF6F7FB),
        Text(
            original: "1.8 s average", translation: "平均 1.8 秒", place: CGPoint(x: 824, y: 508), size: 13, weight: .medium, color: 0x3860EC,
            background: 0xF6F7FB),
    ]

    private static func step(_ index: Int, _ original: String, _ translation: String) -> Text {
        Text(
            original: original, translation: translation, place: CGPoint(x: 344, y: 298 + 84 * CGFloat(index)), size: 16, weight: .semibold,
            color: 0x1C1E26, kind: .heading)
    }

    private static func note(_ index: Int, _ original: String, _ translation: String) -> Text {
        Text(original: original, translation: translation, place: CGPoint(x: 344, y: 322 + 84 * CGFloat(index)), size: 13.5, color: 0x6B707F)
    }

    let page: TranslationPage
    let atlas: Bitmap
    let blocks: [LetteredBlock]

    /// `region` is a part of the display in desktop points.
    init(of region: CGRect, scale: CGFloat) throws {
        let texts = Self.texts.filter { region.contains($0.patch) }
        func pixels(_ rect: CGRect) -> CGRect {
            CGRect(
                x: (rect.minX - region.minX) * scale, y: (rect.minY - region.minY) * scale, width: rect.width * scale, height: rect.height * scale)
        }
        var row: CGFloat = 0
        let places = texts.map { text in
            defer { row += text.patch.height + 1 }
            return CGRect(x: 0, y: row, width: text.patch.width, height: text.patch.height)
        }
        page = TranslationPage(
            blocks: texts.enumerated().map { index, text in
                PageBlock(
                    id: index, kind: text.kind, text: text.original, area: pixels(text.area), lines: [pixels(text.area)], language: "en",
                    isKept: false)
            },
            source: "en", target: "zh-Hant")
        blocks = zip(texts, places).enumerated().map { index, pair in
            let place = CGRect(
                x: pair.1.minX * scale, y: pair.1.minY * scale, width: pair.1.width * scale, height: pair.1.height * scale)
            return LetteredBlock(
                id: index, text: pair.0.translation, area: pixels(pair.0.patch), place: place, isTruncated: false, origin: .model)
        }
        atlas = try Self.draw(texts, at: places, scale: scale)
    }

    private static func draw(_ texts: [Text], at places: [CGRect], scale: CGFloat) throws -> Bitmap {
        let width = (places.map(\.maxX).max() ?? 1) * scale, height = (places.map(\.maxY).max() ?? 1) * scale
        guard let space = CGColorSpace(name: CGColorSpace.displayP3),
              let atlas = Bitmap(width: Int(width), height: Int(height), colorSpace: space) else { throw CaptureError.failed("no memory") }
        atlas.write { bytes, stride in
            memset(bytes, 0, stride * atlas.height)
            guard let context = CGContext(
                data: bytes, width: atlas.width, height: atlas.height, bitsPerComponent: 8, bytesPerRow: stride, space: space,
                bitmapInfo: Bitmap.info.rawValue) else { return }
            context.translateBy(x: 0, y: CGFloat(atlas.height))
            context.scaleBy(x: scale, y: -scale)
            context.textMatrix = CGAffineTransform(scaleX: 1, y: -1)
            for (text, place) in zip(texts, places) {
                context.setFillColor(Text.color(text.background).cgColor)
                context.fill(place)
                context.textPosition = CGPoint(x: text.start.x + place.minX - text.patch.minX, y: text.start.y + place.minY - text.patch.minY)
                CTLineDraw(CTLineCreateWithAttributedString(text.words), context)
            }
        }
        return atlas
    }
}

/// Hands out what was prepared, and ends the way it is told to.
nonisolated struct StageTranslator: Translating {
    enum Ending: Sendable {
        /// Goes on reading for as long as anybody looks.
        case reading
        /// The same while a model is at work.
        case refining
        case outcome(TranslationOutcome)
    }

    let page: TranslationPage
    let atlas: Bitmap
    let blocks: [LetteredBlock]
    let ending: Ending

    @MainActor
    init(_ translation: StageTranslation, _ ending: Ending) {
        page = translation.page
        atlas = translation.atlas
        blocks = translation.blocks
        self.ending = ending
    }

    func translate(
        _ picture: Bitmap, job: TranslateJob, onEvent: @escaping @Sendable (TranslationEvent) -> Void
    ) async throws -> TranslationOutcome {
        if case .reading = ending { try await Task.sleep(for: .seconds(60)) }
        onEvent(.page(page))
        onEvent(.lettered(atlas, blocks))
        if job.model != nil { onEvent(.refining) }
        guard case .outcome(let outcome) = ending else {
            try await Task.sleep(for: .seconds(60))
            return TranslationOutcome()
        }
        return outcome
    }

    func letter(_ picture: Bitmap, job: LetterJob) async throws -> (atlas: Bitmap, blocks: [LetteredBlock]) {
        (atlas, blocks.filter { job.texts[$0.id] != nil })
    }
}
