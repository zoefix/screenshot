import ScreenshotKit

/// Lets the commands of other programs in. Any web page can send one, so they come one at a time, and never into the middle of something that
/// the user is doing.
final class Doorkeeper {
    /// From one command to the next.
    private static let pause = Duration.milliseconds(500)

    /// The user is in the middle of something.
    var isBusy: () -> Bool = { false }
    var onCommand: ((OutsideCommand) -> Void)?

    private let now: () -> ContinuousClock.Instant
    private var isOpen = false
    /// The app may have been started by it, and is not ready yet.
    private var waiting: OutsideCommand?
    private var last: ContinuousClock.Instant?

    /// Checks have a clock of their own.
    init(now: @escaping () -> ContinuousClock.Instant = { ContinuousClock.now }) { self.now = now }

    func receive(_ command: OutsideCommand) {
        guard isOpen else {
            waiting = waiting ?? command
            return
        }
        let moment = now()
        if let last, moment - last < Self.pause { return }
        guard !isBusy() else { return }
        last = moment
        onCommand?(command)
    }

    /// The app is ready. Whoever has been waiting comes in, unless something else has to happen first.
    func open(turningAway: Bool = false) {
        isOpen = true
        if let waiting, !turningAway { receive(waiting) }
        waiting = nil
    }
}
