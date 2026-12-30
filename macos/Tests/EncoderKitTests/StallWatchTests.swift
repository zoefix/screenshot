import Synchronization
import Testing
@testable import EncoderKit

@Suite struct StallWatchTests {
    /// Seconds of a processor for each look, and at which of them it has given up.
    private func looks(_ busy: [Double]) -> [Int] {
        let time = Mutex(0.0), stalls = Mutex(0)
        let watch = StallWatch(clock: { time.withLock { $0 } }, onStall: { stalls.withLock { $0 += 1 } })
        return busy.enumerated().compactMap { index, seconds in
            let before = stalls.withLock { $0 }
            time.withLock { $0 += seconds }
            watch.look()
            return stalls.withLock { $0 } > before ? index : nil
        }
    }

    @Test func whoeverDoesNothingForLongIsStuck() {
        #expect(looks([2, 0.001, 0.002, 0.001, 0, 0, 0, 0]) == [3])
    }

    @Test func aLittleWorkNowAndThenIsEnough() {
        #expect(looks([0, 0, 0.05, 0, 0, 0.3, 0, 0, 1]).isEmpty)
    }
}
