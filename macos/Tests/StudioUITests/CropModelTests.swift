import CoreGraphics
import Testing
@testable import StudioUI

@Suite struct CropModelTests {
    private let bounds = CGRect(x: 0, y: 0, width: 400, height: 300)
    private func crop() -> CropModel { CropModel(area: bounds, bounds: bounds, scale: 2) }

    @Test(arguments: CropModel.Ratio.allCases) func everyRatioFits(ratio: CropModel.Ratio) {
        let crop = crop()
        crop.choose(ratio)
        #expect(bounds.contains(crop.area) && crop.area.width > 100)
        if let value = ratio.value(for: bounds.size) { #expect(abs(crop.area.width / crop.area.height - value) < 0.01) }
    }

    @Test func aRatioStaysWhileResizing() {
        let crop = crop()
        crop.choose(.square)
        crop.pointerDown(at: CGPoint(x: crop.area.maxX, y: crop.area.maxY), reach: 10)
        crop.pointerDragged(to: CGPoint(x: 220, y: 260), proportional: false, fromCenter: false)
        crop.pointerUp()
        #expect(crop.area == CGRect(x: 50, y: 0, width: 260, height: 260))
    }

    @Test func aRatioStaysAtTheEdge() {
        let crop = crop()
        crop.choose(.square)
        crop.pointerDown(at: CGPoint(x: crop.area.maxX, y: crop.area.maxY), reach: 10)
        // There is more room to the right than below.
        crop.pointerDragged(to: CGPoint(x: 400, y: 200), proportional: false, fromCenter: false)
        crop.pointerUp()
        #expect(crop.area == CGRect(x: 50, y: 0, width: 300, height: 300))
    }

    @Test func endsOnWholePixels() {
        let crop = crop()
        crop.pointerDown(at: CGPoint(x: 0, y: 0), reach: 10)
        crop.pointerDragged(to: CGPoint(x: 10.3, y: 20.13), proportional: false, fromCenter: false)
        crop.pointerUp()
        #expect(crop.area == CGRect(x: 10.5, y: 20, width: 389.5, height: 280))
    }

    @Test func resettingShowsEverything() {
        let crop = crop()
        crop.choose(.wide)
        crop.reset()
        #expect(crop.area == bounds && crop.ratio == .free)
    }

    @Test func theKeyboardMovesByPixels() {
        let crop = crop()
        crop.choose(.square)
        let before = crop.area
        crop.nudge(dx: -1, dy: 0)
        #expect(crop.area == before.offsetBy(dx: -0.5, dy: 0))
    }
}
