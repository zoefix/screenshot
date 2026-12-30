import ScreenshotKit

/// Compares what was asked of a page with what it has done. Nearly every app moves a page by one point for each point of the wheel, but some go
/// further and some less far, and some only move by whole lines.
nonisolated struct ScrollGauge {
    /// The height of a line of text, or a little more.
    static let line = 20.0

    /// Points that the page moves for each one that is asked of it.
    private(set) var factor = 1.0
    /// Nobody has compared anything yet.
    private(set) var isUntested = true
    /// Points, since the page was at rest for the last time.
    private(set) var asked = 0.0
    /// The page has gone less far than it should. That may be its habit, or it was only slow. The next time will tell.
    private var suspicion: Double?

    /// Pixels in each point.
    private let scale: Double
    /// Where the page is in the long image, in pixels. Nil before the first picture.
    private var position: Int?
    /// Where it was at rest.
    private var origin = 0

    init(scale: Double) { self.scale = scale }

    var hasPosition: Bool { position != nil }

    /// Points, since the page was at rest for the last time.
    var moved: Double { Double((position ?? origin) - origin) / scale }

    /// Points that the page still has to go for what was asked of it, or less than none if it has gone further than that.
    var ahead: Double { factor * asked - moved }

    mutating func ask(_ points: Int) { asked += Double(points) }

    /// Returns whether the page has moved on since the last picture.
    mutating func see(_ new: Int) -> Bool {
        let last = position
        position = new
        if let last { return new > last }
        origin = new
        return false
    }

    /// Everything that was asked for has come by now, or never will.
    mutating func rest() {
        asked = 0
        origin = position ?? 0
    }

    /// The same for a page that has moved and was left alone for a while, which is the time to find out how far it goes.
    mutating func compare() {
        guard moved > 0, asked > 0 else { return }
        let found = moved / asked, wanted = factor * asked, isFirst = isUntested
        isUntested = false
        if moved >= 0.8 * wanted - Self.line, moved <= 1.1 * wanted + 4 {
            // Of a short way nobody can tell that it was too short.
            if moved >= 0.8 * wanted { suspicion = nil }
            // In a slow app a little may still be missing. As long as nothing speaks against it, that goes on to count.
            if !isFirst { rest() }
            return
        }
        // To go further than it should is dangerous, so that counts at once. To go less far has to happen twice.
        if moved > wanted || suspicion.map({ abs(found / $0 - 1) < 0.3 }) ?? false {
            factor = abs(found - 1) <= 0.2 ? 1 : found.clamped(to: 0.25...8)
            suspicion = nil
        } else {
            suspicion = found
        }
        rest()
    }
}
