import CoreGraphics
import Testing
@testable import ScreenshotAgent

@Suite struct LayoutTests {
    private let screen = CGRect(x: 0, y: 0, width: 1440, height: 900)
    private let bar = CGSize(width: 400, height: 36)

    @Test func toolsGoBelowThenAboveThenInside() {
        #expect(Placement.toolbar(size: bar, around: CGRect(x: 400, y: 200, width: 600, height: 300), in: screen) == CGPoint(x: 500, y: 516))
        #expect(Placement.toolbar(size: bar, around: CGRect(x: 400, y: 200, width: 600, height: 690), in: screen).y == 148)
        let inside = Placement.toolbar(size: bar, around: screen, in: screen)
        #expect(inside.y + bar.height <= screen.maxY - Placement.margin)
        #expect(inside.y > 0)
    }

    @Test func toolsLeaveRoomForTheirOptions() {
        let area = CGRect(x: 400, y: 200, width: 600, height: 600)
        #expect(Placement.toolbar(size: bar, around: area, in: screen).y == 816)
        #expect(Placement.toolbar(size: bar, extra: 46, around: area, in: screen).y == 148)
    }

    /// Above the area there is its size as well.
    @Test func toolsDoNotLieOnTheSize() {
        let size = CGSize(width: 140, height: 28), narrow = CGRect(x: 500, y: 400, width: 300, height: 480)
        let badge = CGRect(origin: Placement.badge(size: size, around: narrow, in: screen), size: size)
        let tools = CGRect(origin: Placement.toolbar(size: bar, extra: 46, around: narrow, badge: badge, in: screen), size: bar)
        #expect(badge.maxY < narrow.minY && tools.maxY <= badge.minY - 8 && screen.contains(tools))
        // Both have room next to each other.
        let wide = CGRect(x: 100, y: 400, width: 1200, height: 480), other = CGRect(origin: Placement.badge(size: size, around: wide, in: screen), size: size)
        #expect(Placement.toolbar(size: bar, extra: 46, around: wide, badge: other, in: screen).y == 400 - 16 - bar.height)
        // There is no room for both.
        let high = CGRect(x: 500, y: 90, width: 300, height: 790), top = CGRect(origin: Placement.badge(size: size, around: high, in: screen), size: size)
        #expect(Placement.toolbar(size: bar, extra: 46, around: high, badge: top, in: screen).y > high.minY)
    }

    @Test func toolsNeverLeaveTheScreen() {
        for x in stride(from: 0.0, through: 1400, by: 100) {
            for y in stride(from: 0.0, through: 880, by: 80) {
                let area = CGRect(x: x, y: y, width: 40, height: 20)
                let frame = CGRect(origin: Placement.toolbar(size: bar, around: area, in: screen), size: bar)
                #expect(screen.contains(frame), "\(area)")
                let loupe = CGRect(origin: Placement.loupe(size: Loupe.size, at: CGPoint(x: x, y: y), in: screen), size: Loupe.size)
                #expect(screen.contains(loupe))
                #expect(!loupe.contains(CGPoint(x: x, y: y)))
            }
        }
    }

    @Test func cardsGoBesideThenBelowThenAbove() {
        let card = CGSize(width: 320, height: 200)
        #expect(Placement.beside(CGRect(x: 400, y: 300, width: 200, height: 30), size: card, in: screen) == CGPoint(x: 610, y: 288))
        #expect(Placement.beside(CGRect(x: 1000, y: 300, width: 200, height: 30), size: card, in: screen) == CGPoint(x: 670, y: 288))
        #expect(Placement.beside(CGRect(x: 100, y: 300, width: 1240, height: 30), size: card, in: screen) == CGPoint(x: 100, y: 340))
        #expect(Placement.beside(CGRect(x: 100, y: 800, width: 1240, height: 30), size: card, in: screen) == CGPoint(x: 100, y: 590))
        for area in [screen, CGRect(x: 1400, y: 880, width: 40, height: 20), CGRect(x: -300, y: -200, width: 200, height: 100)] {
            #expect(screen.contains(CGRect(origin: Placement.beside(area, size: card, in: screen), size: card)), "\(area)")
        }
    }

    @Test func onlyWhatCanBeSeenIsInAnArea() {
        func window(_ id: CGWindowID, _ frame: CGRect) -> WindowInfo { WindowInfo(id: id, frame: frame, appName: nil, processID: 0) }
        let front = window(1, CGRect(x: 0, y: 0, width: 600, height: 900)), behind = window(2, CGRect(x: 100, y: 100, width: 300, height: 300))
        let beside = window(3, CGRect(x: 500, y: 0, width: 400, height: 900)), away = window(4, CGRect(x: 1000, y: 0, width: 400, height: 900))
        let seen = VisibleWindows.inside(CGRect(x: 50, y: 50, width: 800, height: 600), of: [front, behind, beside, away])
        #expect(Set(seen.map(\.id)) == [1, 3])
        #expect(VisibleWindows.inside(.zero, of: []).isEmpty)
    }

    /// Some lie over a whole display without anything in them.
    @Test func whatIsInFrontOfEverythingHidesNothing() {
        func window(_ id: CGWindowID, _ frame: CGRect) -> WindowInfo { WindowInfo(id: id, frame: frame, appName: nil, processID: 0) }
        let page = window(1, CGRect(x: 0, y: 0, width: 800, height: 600)), veil = window(2, screen)
        let popOver = window(3, CGRect(x: 595, y: 20, width: 300, height: 400)), away = window(4, CGRect(x: 1000, y: 20, width: 300, height: 400))
        let areas = [CGRect(x: 100, y: 100, width: 500, height: 300), CGRect(x: 0, y: 700, width: 50, height: 50)]
        #expect(VisibleWindows.inside(areas, of: [page], overlays: [veil, popOver, away]).map(\.id) == [1, 2, 3])
    }

    @Test func thumbnailsStackUpwardsAndStopAtTheTop() {
        let sizes = Array(repeating: CGSize(width: 200, height: 180), count: 6)
        let frames = ThumbnailLayout.frames(for: sizes, in: screen, onRight: true)
        #expect(frames.count == 4)
        #expect(frames[0].maxX == screen.maxX - ThumbnailLayout.edge)
        #expect(frames[1].minY == frames[0].maxY + ThumbnailLayout.gap)
        let low = CGRect(x: 0, y: 0, width: 1440, height: 420)
        #expect(ThumbnailLayout.frames(for: sizes, in: low, onRight: false).count == 2)
    }

    @Test func thumbnailsKeepRoomForTheirButtons() {
        #expect(ThumbnailLayout.size(for: CGSize(width: 10, height: 10)) == CGSize(width: 120, height: 84))
        #expect(ThumbnailLayout.size(for: CGSize(width: 2600, height: 900)) == CGSize(width: 260, height: 90))
    }

    @Test func pixelsAndPointsAgreeOnASecondDisplay() {
        let display = Display(id: 2, frame: CGRect(x: -1728, y: -136, width: 1728, height: 1117), scale: 2)
        #expect(display.pixel(at: CGPoint(x: -1728, y: -136)) == (0, 0))
        #expect(display.pixels(of: CGRect(x: -1628, y: -36, width: 50.5, height: 20)) == CGRect(x: 200, y: 200, width: 101, height: 40))
        #expect(display.snapped(CGPoint(x: -1627.7, y: -35.9)) == CGPoint(x: -1627.5, y: -36))
    }
}

@Suite struct SizeInputTests {
    @Test(arguments: ["1280x720", "1280 × 720", " 1280*720 ", "1280,720", "1280X720", "1280 720"]) func readsPixels(text: String) {
        #expect(SizeInput(text) == .pixels(width: 1280, height: 720))
    }

    @Test func readsProportions() throws {
        let input = try #require(SizeInput("16:9"))
        #expect(input == .ratio(width: 16, height: 9))
        #expect(input.size(for: CGSize(width: 320, height: 50), scale: 2) == CGSize(width: 320, height: 180))
        #expect(SizeInput.pixels(width: 100, height: 60).size(for: .zero, scale: 2) == CGSize(width: 50, height: 30))
    }

    @Test(arguments: ["", "1280", "0x10", "ax10", "1280x720x3", "999999x1"]) func refusesAnythingElse(text: String) {
        #expect(SizeInput(text) == nil)
    }
}
