import CoreGraphics
import IOSurface
import ScreenshotCore
import ScreenshotKit

/// What another process wants to have translated or written, after a look at every value that could do harm.
struct CheckedTranslation: Sendable {
    static let mostBlocks = 5_000, mostLetters = 200_000
    /// A line has a few letters at least.
    private static let mostBoxes = 100_000
    /// Of an address, a key or the name of a model, in bytes. What the user adds to requests may be longer.
    private static let longestSetting = 4_096, longestExtras = 8_192

    /// The picture, with the languages to read it in.
    let picture: CheckedJob
    let model: ModelAccess?
    let page: TranslationPage?

    init(_ job: TranslateJob, of surface: IOSurface) throws {
        let languages = [job.target, job.second] + [job.source].compactMap(\.self)
        guard languages.allSatisfy(CheckedJob.isLanguage) else { throw ReaderError.badInput }
        if let model = job.model {
            guard [model.endpoint, model.model.id, model.key].allSatisfy({ $0.utf8.count <= Self.longestSetting }),
                  model.options.extras.utf8.count <= Self.longestExtras
            else { throw ReaderError.badInput }
        }
        // English is nearly everywhere. Without a wish the reader goes by the languages of the user.
        let languagesToRead: [String] = job.source.map { isSameLanguage(one: $0, other: "en") ? [] : [$0, "en"] } ?? []
        try self.init(region: job.region, scale: job.scale, languages: languagesToRead, model: job.model, page: job.page, of: surface)
    }

    init(_ job: LetterJob, of surface: IOSurface) throws {
        guard job.texts.count <= Self.mostBlocks, job.texts.values.reduce(0, { $0 + $1.utf16.count }) <= Self.mostLetters else {
            throw ReaderError.badInput
        }
        try self.init(region: job.region, scale: job.scale, languages: [], model: nil, page: job.page, of: surface)
    }

    private init(
        region: CGRect, scale: Double, languages: [String], model: ModelAccess?, page: TranslationPage?, of surface: IOSurface
    ) throws {
        picture = try CheckedJob(ReadJob(region: region, scale: scale, languages: languages), of: surface)
        self.model = model
        self.page = page
        if let page { try Self.check(page, width: picture.region.width, height: picture.region.height) }
    }

    /// Everything has to be where the picture is.
    private static func check(_ page: TranslationPage, width: Int, height: Int) throws {
        // Reading rounds, too. None of these is true for something that is no number.
        func isInside(_ box: CGRect) -> Bool {
            box.origin.x >= -1 && box.origin.y >= -1 && box.size.width >= 0 && box.size.height >= 0
                && box.origin.x + box.size.width <= CGFloat(width) + 1 && box.origin.y + box.size.height <= CGFloat(height) + 1
        }
        let blocks = page.blocks.flatMap { (block: PageBlock) -> [CGRect] in [block.area] + block.lines + [block.mark].compactMap(\.self) }
        let boxes = blocks + page.secrets.flatMap(\.areas) + page.contacts
        let languages = [page.target] + [page.source].compactMap(\.self) + page.blocks.compactMap(\.language)
        guard page.blocks.count <= mostBlocks, boxes.count <= mostBoxes, boxes.allSatisfy(isInside),
              page.blocks.reduce(0, { $0 + $1.text.utf16.count }) <= mostLetters, languages.allSatisfy(CheckedJob.isLanguage),
              Set(page.blocks.map(\.id)).count == page.blocks.count, page.blocks.allSatisfy({ UInt32(exactly: $0.id) != nil })
        else { throw ReaderError.badInput }
    }
}
