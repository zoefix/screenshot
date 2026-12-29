import CoreGraphics
import ScreenshotCore
import Synchronization

/// Something a click would select.
nonisolated struct Candidate: Equatable, Sendable {
    enum Kind: Equatable, Sendable {
        case element
        case window(WindowInfo)
        case display
    }

    var rect: CGRect
    var kind: Kind
}

/// Finds what lies under the pointer: elements, then the window, then the display, each larger than the one before.
nonisolated final class CandidateFinder: Sendable {
    private let frames: [Frame]
    private let displays: [Display]
    private let windows: [WindowInfo]
    private let maps = Mutex<[CGDirectDisplayID: ElementMap]>([:])

    /// Smaller elements stay reachable with Shift-Tab but are not what a click means by default.
    private static let smallestDefaultArea: CGFloat = 9000
    /// Something as large as this part of its window is an empty spot of the window: a click there means all of it.
    private static let mostOfWindow: CGFloat = 0.7

    init(displays: [Display], frames: [Frame], windows: [WindowInfo]) {
        self.displays = displays
        self.frames = frames
        self.windows = windows
    }

    /// Looks for elements in every frozen picture. Until this is done only windows and displays are found.
    func analyse() async {
        await withTaskGroup(of: Void.self) { group in
            for frame in frames {
                group.addTask { [self] in
                    let map = frame.picture.read { try? ElementMap(screen: $0, scale: frame.display.scale) }
                    guard let map else { return }
                    maps.withLock { $0[frame.display.id] = map }
                }
            }
        }
    }

    func candidates(at point: CGPoint) -> (found: [Candidate], preferred: Int) {
        guard let display = displays.first(where: { $0.frame.contains(point) }) else { return ([], 0) }
        let window = windows.first { $0.frame.contains(point) }
        let bounds = (window?.frame ?? display.frame).intersection(display.frame)

        var found = elements(at: point, on: display, within: bounds)
        if let window { found.append(Candidate(rect: bounds, kind: .window(window))) }
        found.append(Candidate(rect: display.frame, kind: .display))
        let most = window == nil ? .infinity : bounds.width * bounds.height * Self.mostOfWindow
        let preferred = found.firstIndex { candidate in
            candidate.kind != .element || (Self.smallestDefaultArea..<most).contains(candidate.rect.width * candidate.rect.height)
        }
        return (found, preferred ?? found.count - 1)
    }

    private func elements(at point: CGPoint, on display: Display, within bounds: CGRect) -> [Candidate] {
        guard let map = maps.withLock({ $0[display.id] }) else { return [] }
        let pixel = display.pixel(at: point), area = display.pixels(of: bounds)
        let limit = PixelRect(x: Int(area.minX), y: Int(area.minY), width: Int(area.width), height: Int(area.height))
        return map.elements(atX: pixel.x, y: pixel.y, within: limit).compactMap { box in
            let rect = CGRect(
                x: display.frame.minX + CGFloat(box.x) / display.scale, y: display.frame.minY + CGFloat(box.y) / display.scale,
                width: CGFloat(box.width) / display.scale, height: CGFloat(box.height) / display.scale)
            // An element that fills the window is the window.
            let fillsBounds = rect.width * rect.height > bounds.width * bounds.height * 0.96
            return fillsBounds ? nil : Candidate(rect: rect, kind: .element)
        }
    }
}
