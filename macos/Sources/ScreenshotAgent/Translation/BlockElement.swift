import AppKit

/// A block as VoiceOver finds it: its translation is what is read, and pressing it opens its card.
nonisolated final class BlockElement: NSAccessibilityElement {
    /// Where it is on the screen, counted from the bottom.
    private let place: @MainActor () -> CGRect
    private let onPress: @MainActor () -> Void

    init(place: @escaping @MainActor () -> CGRect, onPress: @escaping @MainActor () -> Void) {
        self.place = place
        self.onPress = onPress
        super.init()
        setAccessibilityRole(.button)
    }

    override func accessibilityFrame() -> NSRect {
        let place = place
        return MainActor.assumeIsolated { place() }
    }

    override func accessibilityPerformPress() -> Bool {
        let press = onPress
        MainActor.assumeIsolated { press() }
        return true
    }
}
