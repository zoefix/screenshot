import CoreGraphics
import Vision

/// Reads short texts by themselves that have been overlooked in the whole picture, or read upside down. That happens to the labels of
/// buttons and tabs, because there is nothing around them that would tell which way is up.
struct CloserLook {
    /// Only says where there is text, in no time.
    static var boxes: DetectTextRectanglesRequest {
        var request = DetectTextRectanglesRequest()
        request.reportCharacterBoxes = false
        return request
    }

    /// So many places in a picture. Each of them takes as long as a twentieth of the picture.
    private static let most = 8
    /// Whatever is less certain than this may be nonsense, and what is more certain than that is none.
    private static let doubtful = 0.4, certain = 0.5
    /// Of the height of a text. Nobody knows how far the letters reach that are to be read.
    private static let margin = CGSize(width: 2, height: 1)

    private let tile: Tile
    private let request: RecognizeTextRequest

    init(_ tile: Tile, _ request: RecognizeTextRequest) {
        self.tile = tile
        self.request = request
    }

    /// The lines with what was missing, and with better ones in place of the doubtful ones.
    func completed(_ lines: [SeenLine], _ boxes: [TextObservation], _ handler: ImageRequestHandler) async throws -> [SeenLine] {
        let missed = boxes.map { tile.pixels(of: $0.boundingBox) }.filter { box in
            Self.isText(box) && !lines.contains { $0.area.covers(tile.place(box)) }
        }
        let wrong = lines.indices.filter { Self.isDoubtful(lines[$0]) }
        guard !missed.isEmpty || !wrong.isEmpty else { return lines }
        var result = lines
        for index in wrong.prefix(Self.most) {
            try Task.checkCancellation()
            let found = try await read(tile.pixels(of: lines[index].area), handler, isLatin: true)
            if let better = found.filter({ $0.area.covers(lines[index].area) || lines[index].area.covers($0.area) }).max(by: { $0.confidence < $1.confidence }) {
                result[index] = better
            }
        }
        for box in missed.prefix(Self.most - min(wrong.count, Self.most)) {
            try Task.checkCancellation()
            for line in try await read(box, handler, isLatin: false) where !result.contains(where: { $0.area.covers(line.area) || line.area.covers($0.area) }) {
                result.append(line)
            }
        }
        return result
    }

    /// Everything that is certain in a part of the picture.
    private func read(_ box: CGRect, _ handler: ImageRequestHandler, isLatin: Bool) async throws -> [SeenLine] {
        let size = CGSize(width: tile.width, height: tile.height)
        let area = box.insetBy(dx: -Self.margin.width * box.height, dy: -Self.margin.height * box.height)
            .intersection(CGRect(origin: .zero, size: size)).integral
        guard !area.isEmpty else { return [] }
        var request = request
        if isLatin { request.recognitionLanguages.sort { $0.languageCode == .english && $1.languageCode != .english } }
        // Vision counts from the bottom, and gives the places in this part of the picture.
        request.regionOfInterest = NormalizedRect(
            imageRect: CGRect(x: area.minX, y: size.height - area.maxY, width: area.width, height: area.height), in: size)
        let part = Tile(area: tile.place(area), width: Int(area.width), height: Int(area.height), inset: .zero, zoom: tile.zoom)
        return try await handler.perform(request).compactMap { SeenLine($0, in: part) }.filter { $0.confidence >= Self.certain && tile.place(box).covers($0.area) }
    }

    /// Icons are about as wide as they are high, and what is very low cannot be read anyway.
    private static func isText(_ box: CGRect) -> Bool { box.height >= 10 && box.width >= 1.4 * box.height }

    private static func isDoubtful(_ line: SeenLine) -> Bool {
        line.confidence < doubtful && line.text.count(where: { $0.isASCII && $0.isLetter }) > 2 && !line.text.contains(where: \.isDense)
    }
}

extension CGRect {
    /// Whether most of another one is in this one.
    fileprivate func covers(_ other: CGRect) -> Bool {
        let common = intersection(other)
        return !common.isNull && 2 * common.width * common.height > other.width * other.height
    }
}
