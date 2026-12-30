import CoreGraphics
import ScreenshotKit
import Vision

/// Finds QR codes and bar codes in a region.
enum CodeFinder {
    /// QR codes first, then from top to bottom.
    static func codes(in pictures: Pictures) async throws -> [FoundCode] {
        var tiles = pictures.tiles.flatMap { $0 }
        // A code may be larger than what the tiles have in common.
        if tiles.count > 1 { tiles.append(Tiling.overview(of: pictures.size)) }
        let request = DetectBarcodesRequest()
        var codes: [FoundCode] = []
        for tile in tiles {
            let observations = try await ImageRequestHandler(pictures.picture(of: tile)).perform(request)
            codes += observations.compactMap { FoundCode($0, in: tile) }
        }
        return distinct(codes).sorted { rank($0) < rank($1) }
    }

    /// Vision takes the pattern of a code for letters, so what is mostly inside of one is no text.
    static func texts(_ lines: [SeenLine], outside codes: [CGRect]) -> [SeenLine] {
        lines.filter { line in !codes.contains { 2 * $0.intersection(line.area).content >= line.area.content } }
    }

    private static func rank(_ code: FoundCode) -> (Int, CGFloat, CGFloat) {
        (code.isQR ? 0 : 1, code.area.minY, code.area.minX)
    }

    /// Each code once, although several pictures may show it. Where a tile has cut one, some kinds of bar codes can
    /// still be read, but they have lost a part of their text.
    static func distinct(_ codes: [FoundCode]) -> [FoundCode] {
        var result: [FoundCode] = []
        for code in codes.sorted(by: { $0.text.count > $1.text.count }) {
            if !result.contains(where: { isSame($0, code) }) { result.append(code) }
        }
        return result
    }

    /// Vision marks no more than a line across the bars of a bar code, and not always the same one.
    private static func isSame(_ code: FoundCode, _ other: FoundCode) -> Bool {
        guard code.text == other.text else { return code.area.isMostlyShared(with: other.area) }
        let reach = max(code.area.width, code.area.height, other.area.width, other.area.height) / 2
        return code.area.insetBy(dx: -reach, dy: -reach).intersects(other.area)
    }
}

extension FoundCode {
    /// Nil when it has no text.
    fileprivate init?(_ observation: BarcodeObservation, in tile: Tile) {
        guard let text = observation.payloadString, !text.isEmpty else { return nil }
        let isQR = observation.symbology == .qr || observation.symbology == .microQR
        self.init(text: text, isQR: isQR, area: tile.place(observation.boundingBox))
    }
}
