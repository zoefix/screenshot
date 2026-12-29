import Foundation
import Vision

/// Finds the lines of text in a region.
struct LineFinder: Sendable {
    private let request: RecognizeTextRequest

    /// Without languages it goes by those of the system.
    init(languages: [String]) {
        var request = RecognizeTextRequest()
        request.recognitionLevel = .accurate
        // Otherwise Vision leaves out what is lower than a 32nd of the picture, which is most of the text on a screen.
        request.minimumTextHeightFraction = 0
        // Would make words out of names, addresses and code.
        request.usesLanguageCorrection = false
        let choice = Languages.choice(
            of: languages, preferred: Locale.preferredLanguages, supported: request.supportedRecognitionLanguages)
        if !choice.isEmpty { request.recognitionLanguages = choice }
        request.automaticallyDetectsLanguage = choice.count != 1
        self.request = request
    }

    func lines(in pictures: Pictures) async throws -> [SeenLine] {
        let lines = try await look(at: pictures)
        // When the system could not load a model, Vision finds nothing instead of saying so. The next time it works.
        return try await lines.isEmpty ? look(at: pictures) : lines
    }

    private func look(at pictures: Pictures) async throws -> [SeenLine] {
        var rows: [[Page]] = []
        for tiles in pictures.tiles {
            var row: [Page] = []
            for tile in tiles {
                let observations = try await pictures.handler(for: tile).perform(request)
                row.append(Page(area: tile.area, lines: observations.compactMap { SeenLine($0, in: tile) }))
            }
            rows.append(row)
        }
        return Page.joined(rows)
    }
}
