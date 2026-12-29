import CoreMedia

/// Turns the times at which something was captured into times of the movie, from which the pauses are cut out.
struct MovieClock {
    private var start: CMTime?
    private var pausedSince: CMTime?
    /// When the last pause has ended, and how long all of them were together.
    private var resumed: CMTime?
    private var skipped = CMTime.zero

    var hasBegun: Bool { start != nil }
    var isPaused: Bool { pausedSince != nil }

    mutating func begin(at time: CMTime) { if start == nil { start = time } }

    mutating func pause(at time: CMTime) {
        guard pausedSince == nil else { return }
        pausedSince = time
    }

    mutating func resume(at time: CMTime) {
        guard let since = pausedSince else { return }
        pausedSince = nil
        // Before the first picture there is nothing to skip.
        guard let start else { return }
        skipped = skipped + max(time - max(since, start), .zero)
        resumed = time
    }

    /// When a sample belongs into the movie. Nil if it is from before the beginning or from a pause. The end of a sample
    /// has to be before the pause, too, or it would overlap with the first one after it.
    func time(of sample: CMTime, lasting duration: CMTime = .zero) -> CMTime? {
        guard let start, sample >= start else { return nil }
        if let pausedSince, sample + duration > pausedSince { return nil }
        if let resumed, sample < resumed { return nil }
        return sample - start - skipped
    }

    /// How long the movie is at a certain moment.
    func length(at time: CMTime) -> CMTime {
        guard let start else { return .zero }
        return max((pausedSince ?? time) - start - skipped, .zero)
    }
}
