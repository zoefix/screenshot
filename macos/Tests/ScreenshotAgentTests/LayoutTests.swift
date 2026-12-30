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
