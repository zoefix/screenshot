import AppKit
import Testing
@testable import StudioUI

@Suite struct PlaceTests {
    private let room = CGRect(x: 0, y: 60, width: 1024, height: 678)

    @Test func aWindowIsNoLargerThanItsScreen() {
        #expect(CGRect(x: -48, y: 0, width: 1120, height: 780).fitted(into: room) == room)
        #expect(CGRect(x: 900, y: 700, width: 400, height: 300).fitted(into: room) == CGRect(x: 624, y: 438, width: 400, height: 300))
        let inside = CGRect(x: 100, y: 100, width: 820, height: 560)
        #expect(inside.fitted(into: room) == inside)
    }

    @Test func editorsAndMoviesBeginOnTheScreen() throws {
        let window = NSWindow(contentRect: .zero, styleMask: [.titled, .resizable], backing: .buffered, defer: true)
        window.isReleasedWhenClosed = false
        window.takePlace(CGSize(width: 90_000, height: 90_000), orThatOf: "nobody has used this name")
        // The main one is where somebody is typing right now, and that may be another one.
        let screen = try #require(window.screen ?? NSScreen.main).visibleFrame
        #expect(screen.contains(window.frame) && window.frame.width > screen.width - 40)
    }
}
