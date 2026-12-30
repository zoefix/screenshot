import CoreVideo
import Foundation
import Vision

/// Finds the lines of text in a region.
struct LineFinder: Sendable {
    /// So many pictures are read at the same time. Two are done in little more than half of the time, and take up no more
    /// than 16 MB.
    private static let atOnce = 2

    /// Reads each line with the model that fits most of it.
    private let request: RecognizeTextRequest
    private let languages: Languages

    /// Without languages it goes by those that somebody prefers in the system.
    init(languages wanted: [String], preferred: [String] = Locale.preferredLanguages) {
        var request = Self.request
        languages = Languages(wanted: wanted, preferred: preferred, supported: request.supportedRecognitionLanguages)
        if !languages.all.isEmpty { request.recognitionLanguages = languages.all }
        request.automaticallyDetectsLanguage = languages.all.count != 1
        self.request = request
    }

    private static var request: RecognizeTextRequest {
        var request = RecognizeTextRequest()
        request.recognitionLevel = .accurate
        // Otherwise Vision leaves out what is lower than a 32nd of the picture, which is most of the text on a screen.
        request.minimumTextHeightFraction = 0
        // Would make words out of names, addresses and code.
        request.usesLanguageCorrection = false
        return request
    }

    func lines(in pictures: Pictures) async throws -> [SeenLine] {
        let lines = try await look(at: pictures)
        // When the system could not load a model, Vision finds nothing instead of saying so. The next time it works.
        return try await lines.isEmpty ? look(at: pictures) : lines
    }

    private func look(at pictures: Pictures) async throws -> [SeenLine] {
        let tiles = pictures.tiles.flatMap(\.self)
        let pages = try await withThrowingTaskGroup(of: (number: Int, page: Page).self) { group in
            var pages: [Int: Page] = [:]
            for (number, tile) in tiles.enumerated() {
                if number >= Self.atOnce, let done = try await group.next() { pages[done.number] = done.page }
                group.addTask {
                    (number, Page(area: tile.area, lines: try await lines(in: pictures.picture(of: tile), of: tile)))
                }
            }
            for try await done in group { pages[done.number] = done.page }
            return pages
        }
        var number = 0
        return Page.joined(pictures.tiles.map { row in
            defer { number += row.count }
            return row.indices.compactMap { pages[number + $0] }
        })
    }

    /// Reads a picture twice when there may be more in it than one kind of writing. Both at once take hardly longer.
    func lines(in picture: CVPixelBuffer, of tile: Tile) async throws -> [SeenLine] {
        let handler = ImageRequestHandler(picture)
        if let writing = languages.likely {
            let (first, second) = try await handler.perform(request, closer(writing))
            return lines(first, second, in: picture, of: tile)
        }
        let first = try await handler.perform(request)
        // Pictures from elsewhere have other languages than those that somebody reads every day.
        guard let writing = Writing(in: first.compactMap { $0.topCandidates(1).first?.string }) else {
            return first.compactMap { SeenLine($0, in: tile) }
        }
        return lines(first, try await handler.perform(closer(writing)), in: picture, of: tile)
    }

    /// Reads all lines with the model for this kind of writing.
    private func closer(_ writing: Writing) -> RecognizeTextRequest {
        var request = Self.request
        request.recognitionLanguages = languages.languages(of: writing)
        request.automaticallyDetectsLanguage = false
        return request
    }

    private func lines(
        _ first: [RecognizedTextObservation], _ second: [RecognizedTextObservation], in picture: CVPixelBuffer, of tile: Tile
    ) -> [SeenLine] {
        CVPixelBufferLockBaseAddress(picture, .readOnly)
        defer { CVPixelBufferUnlockBaseAddress(picture, .readOnly) }
        let proofreader = Proofreader(picture)
        let others = second.compactMap { SeenLine($0, in: tile, proofreader: proofreader) }
        return first.compactMap { observation -> SeenLine? in
            guard let line = SeenLine(observation, in: tile) else { return nil }
            guard !line.text.contains(where: \.isDense) else { return SeenLine(observation, in: tile, proofreader: proofreader) }
            let other = others.filter { $0.area.isMostlyShared(with: line.area) }
                .max { $0.area.intersection(line.area).content < $1.area.intersection(line.area).content }
            return other.flatMap { SecondLook(latin: line, dense: $0)?.line } ?? line
        }
    }
}
