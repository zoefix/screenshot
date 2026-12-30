import CoreGraphics

/// Finds out which windows can be seen in an area, by looking at it in many places.
nonisolated enum VisibleWindows {
    /// Places next to each other, and as many below each other.
    private static let steps = 24

    /// `windows` are those on the screen, the frontmost one first. What is completely behind others is left out.
    static func inside(_ area: CGRect, of windows: [WindowInfo]) -> [WindowInfo] {
        var seen: [WindowInfo] = []
        for index in 0..<(steps * steps) {
            let across = (CGFloat(index % steps) + 0.5) / CGFloat(steps), down = (CGFloat(index / steps) + 0.5) / CGFloat(steps)
            let place = CGPoint(x: area.minX + across * area.width, y: area.minY + down * area.height)
            if let window = windows.first(where: { $0.frame.contains(place) }), !seen.contains(window) { seen.append(window) }
        }
        return seen
    }

    /// The bundle identifiers of all apps in these areas, each of them once and that of `first` before the others.
    @MainActor static func apps(in areas: [CGRect], of windows: [WindowInfo], first: WindowInfo?) -> [String] {
        var apps: [String] = []
        for window in [first].compactMap({ $0 }) + areas.flatMap({ inside($0, of: windows) }) {
            if let app = window.bundleID, !apps.contains(app) { apps.append(app) }
        }
        return apps
    }
}
