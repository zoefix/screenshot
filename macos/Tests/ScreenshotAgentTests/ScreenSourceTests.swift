import CoreGraphics
import Foundation
import Testing
@testable import ScreenshotAgent

/// Goes through what the system says about its windows.
@Suite struct ScreenSourceTests {
    private func entry(_ id: CGWindowID, layer: Int, _ frame: CGRect, alpha: Double = 1, process: pid_t = 1) -> [CFString: Any] {
        [
            kCGWindowNumber: id, kCGWindowLayer: layer, kCGWindowAlpha: alpha, kCGWindowOwnerPID: process, kCGWindowOwnerName: "Notes",
            kCGWindowBounds: frame.dictionaryRepresentation as NSDictionary,
        ]
    }

    @Test func whatOpensFromTheMenuBarIsNoOrdinaryWindow() {
        let large = CGRect(x: 100, y: 100, width: 300, height: 400), modal = Int(CGWindowLevelForKey(.modalPanelWindow))
        let entries: [[CFString: Any]] = [
            entry(1, layer: 25, large), entry(2, layer: 3, large), entry(3, layer: 0, large), entry(4, layer: modal, large),
            // An icon in the menu bar, something that nobody sees, a window of this process, and the desktop.
            entry(5, layer: 25, CGRect(x: 900, y: 0, width: 200, height: 24)), entry(6, layer: 3, large, alpha: 0),
            entry(7, layer: 25, large, process: getpid()), entry(8, layer: -20, large),
        ]
        #expect(SystemScreenSource.overlays(in: entries).map(\.id) == [1, 2])
        #expect(SystemScreenSource.windows(in: entries).map(\.id) == [3, 4])
    }
}
