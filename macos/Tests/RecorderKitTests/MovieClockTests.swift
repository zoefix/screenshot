import CoreMedia
import Testing
@testable import RecorderKit

@Suite struct MovieClockTests {
    private func time(_ seconds: Double) -> CMTime { CMTime(seconds: seconds, preferredTimescale: 1000) }

    @Test func beginsWithTheFirstPicture() {
        var clock = MovieClock()
        #expect(clock.time(of: time(5)) == nil && clock.length(at: time(9)) == .zero)
        clock.begin(at: time(10))
        clock.begin(at: time(11))
        #expect(clock.time(of: time(9.9)) == nil)
        #expect(clock.time(of: time(10)) == .zero && clock.time(of: time(12.5)) == time(2.5))
        #expect(clock.length(at: time(13)) == time(3))
    }

    @Test func pausesAreCutOut() {
        var clock = MovieClock()
        clock.begin(at: time(10))
        clock.pause(at: time(12))
        #expect(clock.time(of: time(11.9)) == time(1.9))
        #expect(clock.time(of: time(11.9), lasting: time(0.2)) == nil, "it reaches into the pause")
        #expect(clock.time(of: time(13)) == nil && clock.length(at: time(20)) == time(2))
        clock.resume(at: time(15))
        #expect(clock.time(of: time(14.9)) == nil, "it was captured during the pause and came late")
        #expect(clock.time(of: time(15)) == time(2) && clock.length(at: time(16)) == time(3))
        clock.pause(at: time(17))
        clock.pause(at: time(18))
        clock.resume(at: time(20))
        #expect(clock.time(of: time(21)) == time(5))
    }

    @Test func aPauseBeforeTheFirstPictureChangesNothing() {
        var clock = MovieClock()
        clock.pause(at: time(1))
        clock.resume(at: time(3))
        clock.begin(at: time(4))
        #expect(clock.time(of: time(5)) == time(1))
    }
}
