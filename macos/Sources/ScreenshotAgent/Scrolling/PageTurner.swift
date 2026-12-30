import AppKit
import ScreenshotKit

/// Turns the page in an area by itself, for as long as the pictures can follow and nobody interferes. All it ever does is to turn the wheel in
/// the middle of the area.
final class PageTurner {
    private static let interval = Duration.milliseconds(16)
    /// After so many steps it looks whether anything has come in front of the rest of the area.
    private static let stepsBetweenLooks = 10
    /// Where it looks then, as parts of the width and of the height. Many things come in at the edges of the screen.
    private static let places: [CGFloat] = [0.02, 0.25, 0.5, 0.75, 0.98]

    /// It has stopped by itself. This is the last thing that happens.
    var onEnd: ((ScrollEnding) -> Void)?

    private let area: CGRect
    private let isHorizontal: Bool
    private let wheel: any ScrollWheel
    private let surroundings: any ScrollSurroundings
    private let clock: () -> Double
    /// The pointer may go there as well.
    private weak var controls: NSWindow?
    private let middle: CGPoint
    private let spots: [CGPoint]

    private var pace: ScrollPace
    private var work: Task<Void, Never>?
    private var isRunning = false
    private var steps = 0
    /// The window with the page, and all windows that may be in the area.
    private var page = 0
    private var windows: Set<Int> = []
    /// The pointer was in the area.
    private var wasInside = false

    /// `area` is in desktop points, with `scale` pixels in each of them. `last` is what is known of the page already. Checks bring a page and a
    /// clock of their own.
    init(
        in area: CGRect, isHorizontal: Bool, scale: CGFloat, last: StitchProgress?, controls: NSWindow?, wheel: any ScrollWheel = SystemWheel(),
        surroundings: any ScrollSurroundings = SystemScrollSurroundings(), clock: @escaping () -> Double = { ProcessInfo.processInfo.systemUptime }
    ) {
        self.area = area
        self.isHorizontal = isHorizontal
        self.controls = controls
        self.wheel = wheel
        self.surroundings = surroundings
        self.clock = clock
        middle = CGPoint(x: area.midX.rounded(), y: area.midY.rounded())
        spots = Self.places.flatMap { across in
            Self.places.map { down in CGPoint(x: area.minX + across * area.width, y: area.minY + down * area.height) }
        }
        pace = ScrollPace(length: Double(isHorizontal ? area.width : area.height), scale: Double(scale), last: last)
    }

    func start() {
        begin()
        work = Task { [weak self] in
            while self?.step() == true { try? await Task.sleep(for: Self.interval) }
        }
    }

    func stop() {
        isRunning = false
        work?.cancel()
        work = nil
        surroundings.isWatching = false
        surroundings.onTouch = nil
    }

    // MARK: Pictures

    /// A new picture of the area is there, and somebody finds out where it belongs.
    func look() { pace.look(at: clock()) }
    func saw(_ progress: StitchProgress) { pace.saw(progress, at: clock()) }

    // MARK: Steps

    /// Everything but the steps, which checks take themselves.
    func begin() {
        page = surroundings.window(at: middle)
        // What is there already is what the user has seen while selecting the area.
        windows = Set([0, page] + spots.map { surroundings.window(at: $0) })
        wasInside = area.contains(surroundings.pointer)
        surroundings.onTouch = { [weak self] in self?.touched(at: $0) }
        surroundings.isWatching = true
        isRunning = true
    }

    /// Returns false when there is nothing more to do.
    func step() -> Bool {
        guard isRunning else { return false }
        if let obstacle = obstacle() {
            end(obstacle)
        } else {
            switch pace.step(at: clock()) {
            case .wait: break
            case .turn(let points): wheel.turn(by: points, isHorizontal: isHorizontal, at: middle)
            case .stop(let ending): end(ending)
            }
        }
        return isRunning
    }

    private func end(_ ending: ScrollEnding) {
        stop()
        onEnd?(ending)
    }

    // MARK: Whoever interferes

    private func touched(at place: CGPoint) {
        // Nobody else hits this very place.
        guard abs(place.x - middle.x) >= 1 || abs(place.y - middle.y) >= 1 else { return }
        end(.paused)
    }

    private func obstacle() -> ScrollEnding? {
        let pointer = surroundings.pointer, home = controls.map { area.union(Desktop.flipped($0.frame)) } ?? area
        if wasInside, !home.contains(pointer) { return .paused }
        wasInside = wasInside || area.contains(pointer)
        guard page != 0, surroundings.window(at: middle) == page else { return .covered }
        steps += 1
        return !steps.isMultiple(of: Self.stepsBetweenLooks) || spots.allSatisfy { isClear($0) } ? nil : .covered
    }

    /// The app with the page may show something small there while it scrolls, such as the address of a link.
    private func isClear(_ spot: CGPoint) -> Bool {
        let window = surroundings.window(at: spot)
        guard !windows.contains(window), let owner = surroundings.owner(of: window) else { return true }
        guard owner == surroundings.owner(of: page) else { return false }
        windows.insert(window)
        return true
    }
}
