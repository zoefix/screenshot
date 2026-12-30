import ScreenshotKit
import Testing
@testable import ScreenshotAgent

/// Single decisions, with made-up progress. Whole pages are in `PageTurnerTests`.
@Suite struct ScrollPaceTests {
    private static let length = 400.0, scale = 2.0
    /// Pixels that the image has after the first picture.
    private static let first = 800

    /// What somebody was told who has asked 60 times a second for a while.
    private struct Answers {
        /// Points, back and forth.
        var forward = 0, back = 0
        var ending: ScrollEnding?
        /// When it has stopped.
        var end = 0.0
    }

    private func ask(_ pace: inout ScrollPace, from start: Double, to end: Double) -> Answers {
        var answers = Answers(), now = start
        while now < end {
            switch pace.step(at: now) {
            case .turn(let points): if points > 0 { answers.forward += points } else { answers.back -= points }
            case .wait: break
            case .stop(let ending):
                answers.ending = ending
                answers.end = now
                return answers
            }
            now += 1.0 / 60
        }
        return answers
    }

    private func progress(_ result: StitchProgress.Result, _ position: Int, length: Int? = nil) -> StitchProgress {
        StitchProgress(result: result, length: length ?? position + Self.first, position: position)
    }

    /// One that has seen the page.
    private func pace(last: StitchProgress? = nil) -> ScrollPace {
        ScrollPace(length: Self.length, scale: Self.scale, last: last ?? progress(.appended, 0))
    }

    // MARK: How far it dares to go

    @Test func nothingMovesBeforeTheFirstPicture() {
        var blind = ScrollPace(length: Self.length, scale: Self.scale)
        let answers = ask(&blind, from: 0, to: 5)
        #expect(answers.forward == 0 && answers.ending == nil)
    }

    /// Somebody is looking at a picture all the time, and nobody knows what is on it.
    @Test func itNeverGetsTooFarAhead() {
        var pace = pace()
        pace.look(at: 0.1)
        let answers = ask(&pace, from: 0.1, to: 10)
        #expect(answers.forward > 0 && Double(answers.forward) <= Self.length / 3)
        #expect(answers.ending == nil, "the page may have moved on that picture")
    }

    @Test func itGetsFasterWhenItGoesWellAndSlowerWhenNot() {
        var pace = pace(), position = 0, now = 0.0, speeds: [Int] = []
        // Every tenth of a second there is a picture with everything that was asked for.
        func goOn(_ rounds: Int) {
            for _ in 0..<rounds {
                let answers = ask(&pace, from: now, to: now + 0.1)
                now += 0.1
                position += Int(Self.scale) * answers.forward
                speeds.append(answers.forward)
                pace.look(at: now)
                pace.saw(progress(.appended, position), at: now)
            }
        }
        goOn(40)
        let top = speeds.suffix(10).reduce(0, +)
        #expect(top > 3 * speeds.prefix(10).reduce(0, +) / 2 && Double(top) <= 900)

        pace.saw(progress(.lost, position), at: now)
        let answers = ask(&pace, from: now, to: now + 0.3)
        now += 0.3
        #expect(answers.back >= Int(Self.length / 8) - 1 && answers.forward == 0)
        // It fits again, a little before the last one.
        position -= Int(Self.scale) * answers.back
        pace.saw(progress(.unchanged, position, length: position + 2 * Self.first), at: now)
        speeds = []
        goOn(4)
        #expect(speeds.reduce(0, +) > 0 && speeds.reduce(0, +) < 3 * top / 10)
    }

    // MARK: When it stops

    @Test func whatDoesNotMoveIsStuckAndNothingElse() {
        var fresh = pace()
        let stuck = ask(&fresh, from: 0, to: 5)
        #expect(stuck.ending == .stuck && stuck.end >= 1.6 && stuck.end < 2)
        // The user has scrolled here, or it has moved before.
        var later = pace(last: progress(.unchanged, 2400))
        let end = ask(&later, from: 0, to: 5)
        #expect(end.ending == .end)
    }

    /// The encoder is slow. While it looks at a picture nobody knows whether the page has moved.
    @Test func itWaitsForThePictureThatSomebodyIsLookingAt() {
        var pace = pace()
        let before = ask(&pace, from: 0, to: 0.3)
        pace.look(at: 0.3)
        let meanwhile = ask(&pace, from: 0.3, to: 4)
        pace.saw(progress(.appended, 60), at: 4)
        let after = ask(&pace, from: 4, to: 4.5)
        #expect(before.ending == nil && meanwhile.ending == nil && after.ending == nil && after.forward > 0)
    }

    @Test func aFullImageStopsItAtOnce() {
        var pace = pace()
        pace.saw(progress(.full, 0), at: 1)
        let answers = ask(&pace, from: 1, to: 2)
        #expect(answers.ending == .full && answers.end == 1)
    }

    /// Whoever has scrolled too fast by hand and then presses the button begins with the way back.
    @Test func itBeginsWithTheWayBack() {
        var pace = pace(last: progress(.lost, 2000, length: 2800))
        let before = ask(&pace, from: 0, to: 0.5)
        pace.saw(progress(.unchanged, 1900, length: 2800), at: 0.5)
        let after = ask(&pace, from: 0.5, to: 1)
        #expect(before.back > 0 && before.forward == 0 && after.back == 0 && after.forward > 0)
    }

    @Test func itDoesNotGoBackForever() {
        var pace = pace()
        pace.saw(progress(.lost, 0), at: 0)
        let answers = ask(&pace, from: 0, to: 20)
        #expect(answers.ending == .lost && answers.back > Int(Self.length) && answers.back < Int(2 * Self.length))
    }

    // MARK: What an app makes of the wheel

    @Test(arguments: [(30, 1.0), (28, 1.0), (15, 1.0), (33, 1.0), (90, 3.0), (600, 8.0)])
    func itFindsOutHowFarAPageGoes(points: Int, factor: Double) {
        var gauge = ScrollGauge(scale: Self.scale)
        _ = gauge.see(0)
        gauge.ask(30)
        let hasMoved = gauge.see(points * Int(Self.scale))
        #expect(hasMoved && gauge.moved == Double(points))
        gauge.compare()
        #expect(gauge.factor == factor && !gauge.isUntested)
    }

    /// An app that did nothing for a moment looks the same as one that goes less far.
    @Test func onlyWhatHappensTwiceIsAHabit() {
        var gauge = ScrollGauge(scale: Self.scale), position = 0
        _ = gauge.see(0)
        func go(_ points: Int, of asked: Int) -> Double {
            gauge.ask(asked)
            position += points * Int(Self.scale)
            _ = gauge.see(position)
            gauge.compare()
            return gauge.factor
        }
        #expect(go(40, of: 200) == 1)
        #expect(go(200, of: 200) == 1)
        #expect(go(40, of: 200) == 1, "it went the whole way in between")
        #expect(go(44, of: 200) == 0.25, "that is as little as it believes")
        // It has never been like that. Now it goes further than it was asked to, and that is not to be waited for.
        #expect(go(200, of: 200) == 1)
    }

    @Test func nothingIsLearntFromAPageThatStands() {
        var gauge = ScrollGauge(scale: Self.scale)
        _ = gauge.see(500)
        gauge.ask(30)
        let hasMoved = gauge.see(500)
        gauge.compare()
        #expect(!hasMoved && gauge.isUntested && gauge.factor == 1 && gauge.asked == 30, "it may still be on its way")
    }
}
