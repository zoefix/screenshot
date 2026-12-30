import CoreGraphics
import Testing
@testable import Canvas

@Suite struct AreaModelTests {
    private let desktop = CGRect(x: 0, y: 0, width: 1000, height: 800)

    private func drawn(_ from: CGPoint, _ to: CGPoint, _ modifiers: AreaModel.Modifiers = []) -> AreaModel {
        var model = AreaModel(bounds: desktop)
        model.beginDrawing(at: from)
        model.continueDrag(to: to, modifiers)
        model.endDrag()
        return model
    }

    @Test func drawsInEveryDirection() {
        let expected = CGRect(x: 100, y: 100, width: 200, height: 100)
        #expect(drawn(CGPoint(x: 100, y: 100), CGPoint(x: 300, y: 200)).rect == expected)
        #expect(drawn(CGPoint(x: 300, y: 200), CGPoint(x: 100, y: 100)).rect == expected)
    }

    @Test func aClickSelectsNothing() {
        #expect(drawn(CGPoint(x: 10, y: 10), CGPoint(x: 10, y: 10)).rect == nil)
    }

    @Test func staysOnTheDesktop() {
        #expect(drawn(CGPoint(x: 900, y: 700), CGPoint(x: 5000, y: 5000)).rect == CGRect(x: 900, y: 700, width: 100, height: 100))
    }

    @Test func shiftMakesASquare() {
        #expect(drawn(CGPoint(x: 100, y: 100), CGPoint(x: 160, y: 300), .proportional).rect == CGRect(x: 100, y: 100, width: 200, height: 200))
    }

    @Test func optionGrowsFromTheCenter() {
        #expect(drawn(CGPoint(x: 500, y: 400), CGPoint(x: 550, y: 430), .fromCenter).rect == CGRect(x: 450, y: 370, width: 100, height: 60))
    }

    @Test func spaceMovesWhileDrawing() {
        var model = AreaModel(bounds: desktop)
        model.beginDrawing(at: CGPoint(x: 100, y: 100))
        model.continueDrag(to: CGPoint(x: 200, y: 200))
        model.continueDrag(to: CGPoint(x: 250, y: 220), .relocating)
        #expect(model.rect == CGRect(x: 150, y: 120, width: 100, height: 100))
        model.continueDrag(to: CGPoint(x: 260, y: 230))
        #expect(model.rect == CGRect(x: 150, y: 120, width: 110, height: 110))
    }

    @Test func movingStopsAtTheEdge() {
        var model = drawn(CGPoint(x: 100, y: 100), CGPoint(x: 300, y: 200))
        let isInside = model.beginAdjusting(at: CGPoint(x: 200, y: 150), reach: 12)
        #expect(isInside)
        model.continueDrag(to: CGPoint(x: -500, y: 150))
        #expect(model.rect == CGRect(x: 0, y: 100, width: 200, height: 100))
    }

    @Test(arguments: AreaModel.Handle.allCases) func everyHandleIsReachable(handle: AreaModel.Handle) {
        let model = drawn(CGPoint(x: 100, y: 100), CGPoint(x: 300, y: 200))
        let point = CGPoint(x: 100 + 200 * handle.anchor.x, y: 100 + 100 * handle.anchor.y)
        #expect(model.handle(at: point, reach: 12) == handle)
    }

    @Test func theMiddleOfATinyAreaMovesIt() {
        let model = drawn(CGPoint(x: 100, y: 100), CGPoint(x: 116, y: 116))
        #expect(model.handle(at: CGPoint(x: 108, y: 108), reach: 6) == nil)
    }

    @Test func resizingOverTheOppositeSideFlips() {
        var model = drawn(CGPoint(x: 100, y: 100), CGPoint(x: 300, y: 200))
        let isInside = model.beginAdjusting(at: CGPoint(x: 300, y: 150), reach: 12)
        #expect(isInside)
        model.continueDrag(to: CGPoint(x: 40, y: 150))
        #expect(model.rect == CGRect(x: 40, y: 100, width: 60, height: 100))
    }

    @Test func aSquareStaysOneAtTheEdge() {
        // The desktop is 800 points high.
        #expect(drawn(CGPoint(x: 100, y: 700), CGPoint(x: 400, y: 750), .proportional).rect == CGRect(x: 100, y: 700, width: 100, height: 100))
        #expect(drawn(CGPoint(x: 50, y: 400), CGPoint(x: 0, y: 100), .proportional).rect == CGRect(x: 0, y: 350, width: 50, height: 50))
        #expect(drawn(CGPoint(x: 60, y: 400), CGPoint(x: 160, y: 420), [.proportional, .fromCenter]).rect == CGRect(x: 0, y: 340, width: 120, height: 120))
    }

    @Test func proportionalResizeKeepsTheRatioAndTheAnchor() {
        var model = drawn(CGPoint(x: 100, y: 100), CGPoint(x: 300, y: 200))
        let isInside = model.beginAdjusting(at: CGPoint(x: 300, y: 200), reach: 12)
        #expect(isInside)
        model.continueDrag(to: CGPoint(x: 500, y: 210), .proportional)
        #expect(model.rect == CGRect(x: 100, y: 100, width: 400, height: 200))
    }

    @Test func arrowKeysMoveAndGrow() {
        var model = drawn(CGPoint(x: 100, y: 100), CGPoint(x: 300, y: 200))
        model.nudge(dx: -0.5, dy: 0.5)
        #expect(model.rect == CGRect(x: 99.5, y: 100.5, width: 200, height: 100))
        model.grow(dx: -1000, dy: 0.5, step: 0.5)
        #expect(model.rect == CGRect(x: 99.5, y: 100.5, width: 0.5, height: 100.5))
    }
}
