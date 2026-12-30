import CoreGraphics
import ScreenshotKit
import Testing
@testable import ScreenshotAgent

/// Whole pages from the beginning to the end, and whatever may come in between.
@Suite struct PageTurnerTests {
    @Test func itGoesToTheEndAndNowhereElse() {
        let page = MadeUpPage(size: 5000)
        page.play(page.turner())
        #expect(page.ending == .end && page.progress?.length == page.pixels)
        #expect(page.turns.allSatisfy { $0.points > 0 && !$0.isHorizontal && $0.place == MadeUpPage.middle })
        #expect(!page.isWatching && page.onTouch == nil)
    }

    @Test func itAlsoGoesSideways() {
        let page = MadeUpPage(size: 5000, isHorizontal: true)
        page.play(page.turner())
        #expect(page.ending == .end && page.progress?.length == page.pixels)
        #expect(page.turns.allSatisfy { $0.points > 0 && $0.isHorizontal })
    }

    /// Whatever the app makes of the wheel, and however long everything takes.
    @Test(arguments: [
        MadeUpPage.Habits(), MadeUpPage.Habits(factor: 0.5), MadeUpPage.Habits(factor: 2), MadeUpPage.Habits(factor: 3),
        MadeUpPage.Habits(line: 17), MadeUpPage.Habits(delay: 12), MadeUpPage.Habits(work: 12), MadeUpPage.Habits(work: 30),
        MadeUpPage.Habits(line: 17, delay: 8, work: 10),
    ])
    func thePicturesCanAlwaysFollow(habits: MadeUpPage.Habits) throws {
        let page = MadeUpPage(size: 5000, habits)
        page.play(page.turner())
        #expect(page.ending == .end && page.widest > 0 && page.widest <= 1.0 / 3)
        // An app that moves by whole lines may leave out the last one.
        let length = try #require(page.progress).length
        #expect(length > page.pixels - Int(MadeUpPage.scale * max(habits.line, 1)))
    }

    /// A page that loads while it moves does nothing for a moment and then everything at once. That is neither its end nor its habit, and
    /// what comes at once must not be too much.
    @Test(arguments: [0.5, 1, 2], [
        MadeUpPage.Habits(jitter: 40), MadeUpPage.Habits(work: 12, jitter: 40), MadeUpPage.Habits(hang: (every: 200, lasts: 45)),
        MadeUpPage.Habits(work: 12, hang: (every: 240, lasts: 60)), MadeUpPage.Habits(hang: (every: 300, lasts: 90)),
    ])
    func anAppMayTakeItsTime(factor: Double, habits: MadeUpPage.Habits) {
        var habits = habits
        habits.factor = factor
        for dice in 1...6 as ClosedRange<UInt64> {
            let page = MadeUpPage(size: 3000, habits, dice: dice)
            page.play(page.turner(), seconds: 120)
            #expect(page.ending == .end && page.progress?.length == page.pixels && page.widest <= 0.5)
        }
    }

    @Test func aVideoDoesNotHideTheEnd() {
        let page = MadeUpPage(size: 3000)
        page.isRestless = true
        page.play(page.turner())
        #expect(page.ending == .end && page.progress?.length == page.pixels)
    }

    @Test(arguments: [false, true]) func aPageThatDoesNotMoveIsNoEnd(isRestless: Bool) {
        let page = MadeUpPage(size: Double(MadeUpPage.area.height))
        page.isRestless = isRestless
        page.play(page.turner(), seconds: 2)
        #expect(page.ending == .stuck && !page.turns.isEmpty)
    }

    @Test func aFullImageIsTheEndOfIt() {
        let page = MadeUpPage(size: 9000)
        page.longest = 6000
        page.play(page.turner())
        #expect(page.ending == .full)
    }

    @Test func itGoesOnWhereItHasStopped() {
        let page = MadeUpPage(size: 5000), first = page.turner()
        page.play(first, seconds: 2)
        #expect(page.ending == nil)
        first.stop()
        #expect(!first.step() && !page.isWatching)
        page.play(page.turner())
        #expect(page.ending == .end && page.progress?.length == page.pixels)
        // Nothing moves any more, but this page has.
        page.play(page.turner())
        #expect(page.ending == .end)
    }

    // MARK: Pictures that do not fit

    @Test func itGoesBackForWhatItHasLost() {
        let page = MadeUpPage(size: 5000), turner = page.turner()
        page.play(turner, seconds: 2)
        page.jump(by: 700)
        page.play(turner)
        #expect(page.ending == .end && page.progress?.length == page.pixels)
        #expect(page.pointsBack > 0)
    }

    @Test func itGivesUpWhenNothingFitsAnyMore() {
        let page = MadeUpPage(size: 5000), turner = page.turner()
        page.play(turner, seconds: 2)
        page.isReplaced = true
        page.play(turner, seconds: 10)
        #expect(page.ending == .lost)
        #expect(page.pointsBack > Int(MadeUpPage.area.height))
    }

    // MARK: Whoever interferes

    @Test func theUserTakesOver() {
        let page = MadeUpPage(size: 5000), turner = page.turner()
        page.play(turner, seconds: 1)
        let turns = page.turns.count
        // Its own wheel comes back from the system.
        page.onTouch?(MadeUpPage.middle)
        #expect(page.ending == nil && page.isWatching)
        page.onTouch?(CGPoint(x: 1200, y: 700))
        #expect(page.ending == .paused && !page.isWatching && !turner.step() && page.turns.count == turns)
    }

    @Test func thePointerMayComeButNotLeave() {
        let page = MadeUpPage(size: 9000), turner = page.turner()
        for place in [CGPoint(x: 1200, y: 700), CGPoint(x: 300, y: 300), CGPoint(x: 110, y: 440)] {
            page.pointer = place
            page.play(turner, seconds: 1)
            #expect(page.ending == nil)
        }
        page.pointer = CGPoint(x: 90, y: 440)
        page.play(turner, seconds: 1)
        #expect(page.ending == .paused)
    }

    @Test(arguments: [CGRect(x: 350, y: 200, width: 100, height: 100), CGRect(x: 600, y: 40, width: 300, height: 60)])
    func somethingComesInFrontOfThePage(frame: CGRect) {
        let page = MadeUpPage(size: 9000), turner = page.turner()
        page.play(turner, seconds: 1)
        page.windows = [(frame, 12)]
        page.play(turner, seconds: 1)
        #expect(page.ending == .covered)
    }

    /// What was there from the beginning may stay, windows of this app are in no picture, and the app with the page may do as it likes.
    @Test func notEveryWindowIsInTheWay() {
        let page = MadeUpPage(size: 9000), corner = (frame: CGRect(x: 600, y: 40, width: 300, height: 60), number: 12)
        page.windows = [corner]
        let turner = page.turner()
        page.play(turner, seconds: 1)
        page.windows = [corner, (CGRect(x: 100, y: 330, width: 100, height: 50), 0), (CGRect(x: 100, y: 430, width: 300, height: 20), 8)]
        page.play(turner, seconds: 1)
        #expect(page.ending == nil)
    }

    /// But only the page itself gets the wheel.
    @Test(arguments: [0, 8]) func whateverLiesOnTheMiddleIsInTheWay(number: Int) {
        let page = MadeUpPage(size: 9000), turner = page.turner()
        page.play(turner, seconds: 1)
        page.windows = [(CGRect(x: 350, y: 200, width: 100, height: 100), number)]
        page.play(turner, seconds: 1)
        #expect(page.ending == .covered)
    }

    /// The wheel would turn a window of this app instead.
    @Test func itDoesNotBeginBelowAWindowOfThisApp() {
        let page = MadeUpPage(size: 9000)
        page.windows = [(CGRect(x: 350, y: 200, width: 100, height: 100), 0)]
        page.play(page.turner(), seconds: 1)
        #expect(page.ending == .covered && page.turns.isEmpty)
    }
}
