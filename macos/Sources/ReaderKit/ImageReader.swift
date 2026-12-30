import CoreGraphics
import Foundation
import IOSurface
import ScreenshotCore
import ScreenshotKit

/// Finds text, codes and what should stay private in a picture that another process has sent.
enum ImageReader {
    /// `progress` is called from time to time, so that somebody can tell a long wait from an endless one.
    static func read(
        _ surface: IOSurface, job: ReadJob, progress: @escaping @Sendable () -> Void = {}
    ) async throws -> ReadResult {
        let checked = try CheckedJob(job, of: surface)
        guard job.findsText || job.findsSecrets else {
            return ReadResult(codes: try await CodeFinder.codes(in: Pictures(of: checked, progress: progress)))
        }
        let findings = try await findings(in: checked, withCodes: job.findsCodes, withSecrets: job.findsSecrets, progress: progress)
        guard job.findsText else { return ReadResult(codes: findings.codes, secrets: findings.secrets) }
        return ReadResult(
            blocks: findings.arrangement.blocks.map { TextBlock($0, of: findings.lines, withWords: job.findsWords) },
            text: findings.arrangement.text, layout: findings.arrangement.layout, codes: findings.codes, secrets: findings.secrets)
    }

    /// The text of a picture, before a result is made of it.
    static func findings(
        in job: CheckedJob, withCodes: Bool, withSecrets: Bool, progress: @escaping @Sendable () -> Void
    ) async throws -> Findings {
        let pictures = Pictures(of: job, progress: progress)
        let codes = try await withCodes ? CodeFinder.codes(in: pictures) : []
        // Vision takes the pattern of a code for letters.
        let lines = try await LineFinder(languages: job.languages).lines(in: pictures).filter { line in
            !codes.contains { 2 * $0.area.intersection(line.area).content >= line.area.content }
        }
        let arrangement = arrangeLines(lines: lines.map { PlacedLine($0) })
        let secrets = withSecrets
            ? SecretFinder.secrets(
                in: lines, blocks: arrangement.blocks, scale: job.scale, bounds: CGRect(origin: .zero, size: pictures.size))
            : []
        return Findings(lines: lines, arrangement: arrangement, codes: codes, secrets: secrets)
    }

    /// Reads a small picture the way every other one is read, so that the system has a model ready afterwards. True
    /// after the last one.
    static func prepare(step: Int) async -> Bool {
        let samples = Sample.texts(for: Locale.preferredLanguages)
        guard samples.indices.contains(step) else { return true }
        if let picture = Sample.picture(of: samples[step]) {
            _ = try? await read(picture.surface, job: ReadJob(region: CGRect(origin: .zero, size: picture.size), scale: 2))
        }
        return step == samples.count - 1
    }
}

/// What was found in a picture. Places are in pixels of the region.
struct Findings: Sendable {
    let lines: [SeenLine]
    /// Its blocks name the lines by their numbers.
    let arrangement: Arrangement
    var codes: [FoundCode] = []
    var secrets: [FoundSecret] = []
}

extension PlacedLine {
    init(_ line: SeenLine) {
        self.init(
            text: line.text, x: line.area.minX, y: line.area.minY, width: line.area.width, height: line.area.height)
    }
}

extension TextBlock {
    fileprivate init(_ block: ArrangedBlock, of seen: [SeenLine], withWords: Bool) {
        let lines = block.lines.map { number -> TextLine in
            let line = seen[Int(number)]
            let words = withWords ? line.words().map { TextWord(range: $0.range, area: $0.area) } : []
            return TextLine(text: line.text, area: line.area, confidence: line.confidence, words: words)
        }
        self.init(kind: Kind(block.kind), lines: lines, text: block.text, area: .around(lines.map(\.area)))
    }
}

extension TextBlock.Kind {
    init(_ kind: BlockKind) {
        switch kind {
        case .paragraph: self = .paragraph
        case .heading: self = .heading
        case .listItem: self = .item
        case .tableCell: self = .cell
        case .button: self = .button
        }
    }
}
