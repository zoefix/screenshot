import CoreGraphics
import ScreenshotKit

/// Finds what should not leave this Mac by accident: e-mail addresses, phone numbers, card numbers and keys.
nonisolated struct SecretFinder: Sendable {
    var reader: any TextReading = ReaderClient()

    /// Both the area and the places are in desktop points.
    func places(in area: CGRect, of frames: [Frame]) async throws -> [CGRect] {
        var places: [CGRect] = []
        for frame in frames {
            let display = frame.display, part = area.intersection(display.frame)
            guard !part.isEmpty else { continue }
            let region = display.pixels(of: part)
            let job = ReadJob(region: region, scale: display.scale, findsText: false, findsCodes: false, findsSecrets: true)
            for found in try await reader.read(frame.picture, job: job).secrets.flatMap(\.areas) {
                let place = CGRect(
                    x: display.frame.minX + (region.minX + found.minX) / display.scale,
                    y: display.frame.minY + (region.minY + found.minY) / display.scale,
                    width: found.width / display.scale, height: found.height / display.scale)
                places.append(place.intersection(part))
            }
        }
        return places
    }
}
