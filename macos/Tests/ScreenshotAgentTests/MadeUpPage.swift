import CoreGraphics
import ScreenshotKit
@testable import ScreenshotAgent

/// A page on a made-up screen, with the app that it belongs to, and with somebody who puts pictures of it together. It moves a moment after it was
/// asked to, and the pictures of that come later still. Nothing here waits: the time goes on with every step, 60 of them a second.
final class MadeUpPage: ScrollWheel, ScrollSurroundings {
    /// What an app makes of the wheel, and how long everything takes.
    nonisolated struct Habits: Sendable {
        /// Points that the page moves for each one of the wheel.
        var factor = 1.0
        /// The height of its lines, if it only moves by whole ones.
        var line = 0.0
        /// Steps until the page moves.
        var delay = 2
        /// Steps that it takes to put a picture in its place.
        var work = 4
        /// Up to so many steps more until the page moves, different every time.
        var jitter = 0
        /// The app does nothing at all for `lasts` steps, once in every `every`.
        var hang: (every: Int, lasts: Int)?
    }

    static let area = CGRect(x: 100, y: 50, width: 600, height: 400), middle = CGPoint(x: 400, y: 250), scale = 2.0
    /// Of the window with the page. All below 10 belong to the same app.
    static let number = 7

    /// Something on it moves all the time, such as a video.
    var isRestless = false
    /// Pixels that the long image can have.
    var longest = Int.max
    /// Everything on it is something else by now.
    var isReplaced = false

    // What goes on around it.
    var pointer = CGPoint(x: 900, y: 100)
    /// In front of the page, with their numbers.
    var windows: [(frame: CGRect, number: Int)] = []
    var onTouch: ((CGPoint) -> Void)?
    var isWatching = false

    // What has come of it.
    private(set) var turns: [(points: Int, isHorizontal: Bool, place: CGPoint)] = []
    private(set) var progress: StitchProgress?
    private(set) var ending: ScrollEnding?
    /// How far it has moved from one picture that fitted to the next, as a part of the area.
    private(set) var widest = 0.0

    /// Points, along the way that it moves: of the page, and of the area.
    private let size: Double, length: Double
    private let isHorizontal: Bool
    private let habits: Habits
    private var step = 0
    /// Different numbers, but the same in every run.
    private var dice: UInt64
    private var orders: [(step: Int, points: Double)] = []
    private var goal = 0.0
    // Pictures, each of which is only the place where it was taken: the last one, one that waits, and one that somebody is looking at.
    private var shown: Double?
    private var waiting: Double?
    private var current: Double?
    private var currentEnd = 0
    /// Where the last one that fitted belongs, and the one that is furthest down.
    private var last: Double?
    private var furthest: Double?

    init(size: Double, isHorizontal: Bool = false, _ habits: Habits = Habits(), dice: UInt64 = 1) {
        self.size = size
        self.dice = dice
        self.isHorizontal = isHorizontal
        self.habits = habits
        length = Double(isHorizontal ? Self.area.width : Self.area.height)
    }

    /// Of the whole page.
    var pixels: Int { inPixels(size) }

    /// How far it was turned back altogether.
    var pointsBack: Int { turns.reduce(0) { $0 - min($1.points, 0) } }

    /// Something that goes on where another one has stopped.
    func turner() -> PageTurner {
        ending = nil
        let turner = PageTurner(
            in: Self.area, isHorizontal: isHorizontal, scale: Self.scale, last: progress, controls: nil, wheel: self, surroundings: self,
            clock: { [unowned self] in Double(step) / 60 })
        turner.onEnd = { [unowned self] in ending = $0 }
        turner.begin()
        return turner
    }

    /// Until it has stopped, or so many seconds are over.
    func play(_ turner: PageTurner, seconds: Double = 60) {
        let end = step + Int(seconds * 60)
        while step < end, turner.step() { live(turner) }
    }

    /// It goes somewhere else by itself.
    func jump(by points: Double) { goal += points }

    // MARK: ScrollWheel and ScrollSurroundings

    func turn(by points: Int, isHorizontal: Bool, at place: CGPoint) {
        turns.append((points: points, isHorizontal: isHorizontal, place: place))
        orders.append((step: max(step + habits.delay + roll(habits.jitter), orders.last?.step ?? 0), points: Double(points)))
    }

    private func roll(_ most: Int) -> Int {
        dice = dice &* 6_364_136_223_846_793_005 &+ 1_442_695_040_888_963_407
        return Int((dice >> 33) % UInt64(most + 1))
    }

    private var isHanging: Bool { habits.hang.map { step % $0.every >= $0.every - $0.lasts } ?? false }

    func window(at place: CGPoint) -> Int { windows.first { $0.frame.contains(place) }?.number ?? Self.number }
    func owner(of window: Int) -> pid_t? { window < 10 ? 1 : 2 }

    // MARK: One sixtieth of a second

    private func live(_ turner: PageTurner) {
        step += 1
        while !isHanging, let order = orders.first, order.step <= step {
            orders.removeFirst()
            goal = (goal + habits.factor * order.points).clamped(to: 0...max(size - length, 0))
        }
        let offset = habits.line > 0 ? (goal / habits.line).rounded(.down) * habits.line : goal
        // At most 20 pictures a second, and none as long as nothing changes.
        if step.isMultiple(of: 3), !isHanging, offset != shown || isRestless {
            shown = offset
            waiting = offset
        }
        if let picture = current, step >= currentEnd {
            let found = place(picture)
            current = nil
            progress = found
            turner.saw(found)
        }
        if current == nil, let picture = waiting {
            waiting = nil
            current = picture
            currentEnd = step + habits.work
            turner.look()
        }
    }

    /// Like the real one, this needs an eighth of the area in both of two pictures.
    private func place(_ picture: Double) -> StitchProgress {
        guard let last, let furthest else {
            self.last = picture
            self.furthest = picture
            return StitchProgress(result: .appended, length: inPixels(length), position: 0)
        }
        let reach = 0.875 * length, image = inPixels(furthest + length)
        guard !isReplaced, abs(picture - furthest) <= reach || abs(picture - last) <= reach else {
            return StitchProgress(result: .lost, length: image, position: inPixels(last))
        }
        if picture > furthest, inPixels(picture + length) > longest {
            return StitchProgress(result: .full, length: image, position: inPixels(last))
        }
        widest = max(widest, abs(picture - last) / length)
        self.last = picture
        guard picture > furthest else { return StitchProgress(result: .unchanged, length: image, position: inPixels(picture)) }
        self.furthest = picture
        return StitchProgress(result: .appended, length: inPixels(picture + length), position: inPixels(picture))
    }

    private func inPixels(_ points: Double) -> Int { Int(points * Self.scale) }
}
