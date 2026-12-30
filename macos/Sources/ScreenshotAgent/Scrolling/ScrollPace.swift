import ScreenshotKit

/// Decides how far a page is turned next, going by the pictures that were put together so far: never by more than a third of the area from one of
/// them to the next, more slowly after one was lost, and faster again when it goes well. Knows nothing of windows, events and clocks: times are
/// in seconds since any moment, and distances in points.
nonisolated struct ScrollPace {
    enum Step: Equatable {
        /// Points of the wheel toward the end of the page, or back if there are less than none.
        case turn(Int)
        case wait
        case stop(ScrollEnding)
    }

    /// A page that has not moved for this long, although it was asked to, is at its end. Many load what comes next only then.
    private static let stillness = 1.6...4.0
    /// After this time nothing that was asked for is still on its way.
    private static let patience = 0.4...2.0
    /// If nobody looks at a picture for this long, none is waiting either.
    private static let margin = 0.1
    /// How often it goes back for a picture that fits before it gives up.
    private static let mostReturns = 8

    /// Of the area, along the page.
    private let length: Double
    private let scale: Double
    /// Points a second.
    private let topSpeed: Double
    /// Enough to see something move in any app, even in one that moves by whole lines.
    private let leastRoom: Double

    private var speed: Double
    /// How far the page may get ahead of the pictures.
    private var room: Double
    private var gauge: ScrollGauge
    /// The page has gone further than it was asked to. It has to rest, so that somebody can compare.
    private var isSettling = false
    /// Less than a point of the wheel.
    private var remainder = 0.0
    private var lastStep: Double?
    private var lastTurn = -Double.infinity
    /// When the last picture was taken that shows it further down.
    private var lastMove = -Double.infinity
    /// How long the app has taken to do what it was asked to, when it was slow. It is forgotten little by little.
    private var response = 0.0

    /// Since when the page has been asked to move without doing so, and how far.
    private var stillSince: Double?
    private var pushed = 0.0
    private var hasMoved: Bool

    /// Somebody is looking at a picture, and since when. If not, when that has ended.
    private var isLooking = false
    private var lookStart = -Double.infinity
    private var lookEnd = -Double.infinity
    /// Until when the pictures so far show what the page has done.
    private var seenUntil = -Double.infinity

    private var isLost = false
    private var isFull = false
    /// How far it still has to go back, how often it has done so, and how many pixels the image had by then.
    private var wayBack = 0.0
    private var returns = 0
    private var lengthAtLoss = 0

    /// `length` is that of the area along the page, with `scale` pixels in each point. `last` is what is known of the page already.
    init(length: Double, scale: Double, last: StitchProgress? = nil) {
        self.length = length
        self.scale = scale
        topSpeed = min(1.5 * length, 900)
        leastRoom = min(max(length / 12, 1.5 * ScrollGauge.line), length / 3)
        speed = topSpeed / 3
        room = leastRoom
        gauge = ScrollGauge(scale: scale)
        // If more than one picture is there and nothing moves any more, this is the end.
        hasMoved = last.map { Double($0.length) > length * scale + 1 } ?? false
        if let last { saw(last, at: -.infinity) }
    }

    // MARK: Pictures

    /// Somebody begins to find out where a new picture belongs. It may have been waiting for that, and be as old as the last look.
    mutating func look(at now: Double) {
        if now - lookEnd >= Self.margin { seenUntil = now }
        (isLooking, lookStart) = (true, now)
    }

    mutating func saw(_ progress: StitchProgress, at now: Double) {
        (isLooking, lookEnd, seenUntil) = (false, now, lookStart)
        switch progress.result {
        case .full: isFull = true
        case .lost: if !isLost { lose(progress) }
        case .appended, .unchanged: fit(progress)
        }
    }

    private mutating func fit(_ progress: StitchProgress) {
        let isFresh = isLost || !gauge.hasPosition, isFurther = gauge.see(progress.position)
        if Double(progress.length - lengthAtLoss) > scale * length / 2 { returns = 0 }
        guard !isFresh else {
            (isLost, isSettling, stillSince) = (false, false, nil)
            return gauge.rest()
        }
        guard isFurther else { return }
        if let stillSince { response = max(seenUntil - stillSince, 0.9 * response) }
        (stillSince, pushed, hasMoved, lastMove) = (nil, 0, true, seenUntil)
        if gauge.ahead < -8 { isSettling = true }
        speed = min(1.12 * speed, topSpeed)
        room = min(1.3 * room, length / 3)
    }

    private mutating func lose(_ progress: StitchProgress) {
        isLost = true
        lengthAtLoss = progress.length
        speed = max(speed / 2, topSpeed / 8)
        room = max(room / 2, leastRoom)
        goBack(max(gauge.ahead, 0) + length / 8)
    }

    /// Until when it is known what the page has done. As long as there is no new picture it has done nothing.
    private func knownUntil(_ now: Double) -> Double { isLooking || now - lookEnd < Self.margin ? seenUntil : now }

    // MARK: Turning

    private var stillness: Double { (3 * response).clamped(to: Self.stillness) }

    /// Whether everything that was asked for has come.
    private func isSettled(_ known: Double) -> Bool { known - max(lastTurn, lastMove) >= (1.5 * response).clamped(to: Self.patience) }

    /// To be asked many times a second.
    mutating func step(at now: Double) -> Step {
        let elapsed = min(now - (lastStep ?? now), 0.1), known = knownUntil(now)
        lastStep = now
        if isFull { return .stop(.full) }
        if isLost { return stepBack(at: now, known) }
        guard gauge.hasPosition else { return .wait }
        if let stillSince, known - stillSince >= stillness, pushed >= 2 * ScrollGauge.line { return .stop(hasMoved ? .end : .stuck) }
        let free = free
        guard free >= 1 else {
            if isSettled(known) { settle() }
            return .wait
        }
        remainder += min(speed * elapsed, free) / gauge.factor
        let points = Int(remainder)
        guard points > 0 else { return .wait }
        remainder -= Double(points)
        gauge.ask(points)
        pushed += gauge.factor * Double(points)
        stillSince = stillSince ?? now
        lastTurn = now
        return .turn(points)
    }

    private mutating func settle() {
        guard gauge.moved > 0 else {
            // It is at its end, or it does nothing at the moment and will do all of it at once. Only so much more that every app would move.
            if pushed < 2 * ScrollGauge.line { gauge.rest() }
            return
        }
        // Whatever has not come yet may still do so, and together with that it must not go too far.
        let missing = max(gauge.ahead, 0)
        gauge.compare()
        if gauge.asked == 0, missing > ScrollGauge.line { room = min(room, max(length / 3 - missing, leastRoom)) }
        isSettling = false
    }

    /// Points that the page may still go before there is another picture of it.
    private var free: Double {
        if isSettling { return 0 }
        if gauge.isUntested { return leastRoom - gauge.asked }
        guard gauge.factor != 1 else { return room - max(gauge.ahead, 0) }
        // Nobody knows exactly how far such an app goes, so this is more careful, and compares again after every length of the area.
        return gauge.factor * gauge.asked < length ? min(room, length / 5) - max(gauge.ahead, 0) : 0
    }

    private mutating func goBack(_ distance: Double) {
        returns += 1
        wayBack = distance
    }

    /// Until a picture fits again.
    private mutating func stepBack(at now: Double, _ known: Double) -> Step {
        guard returns <= Self.mostReturns else { return .stop(.lost) }
        guard wayBack >= 1 else {
            if isSettled(known) { goBack(length / 4) }
            return .wait
        }
        // Who knows whether it really goes less far than it is asked to. If so, it only takes longer.
        let factor = max(gauge.factor, 1), points = max(1, Int(min(wayBack, leastRoom) / factor))
        wayBack -= factor * Double(points)
        lastTurn = now
        return .turn(-points)
    }
}
