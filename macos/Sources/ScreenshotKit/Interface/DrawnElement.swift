import AppKit

/// Something that is only drawn, the way VoiceOver finds it: a view for each would cost more than it is worth, and hardly anybody asks.
public final class DrawnElement: NSAccessibilityElement {
    /// Where it is on the screen, counted from the bottom.
    private let place: @MainActor () -> CGRect
    private let onPress: (@MainActor () -> Void)?

    public init(_ role: NSAccessibility.Role, place: @escaping @MainActor () -> CGRect, onPress: (@MainActor () -> Void)? = nil) {
        self.place = place
        self.onPress = onPress
        super.init()
        setAccessibilityRole(role)
    }

    public override func accessibilityFrame() -> NSRect {
        let place = place
        return MainActor.assumeIsolated { place() }
    }

    public override func accessibilityPerformPress() -> Bool {
        guard let onPress else { return false }
        MainActor.assumeIsolated { onPress() }
        return true
    }

    /// Only what can be pressed says so.
    public override func isAccessibilitySelectorAllowed(_ selector: Selector) -> Bool {
        if selector == #selector(accessibilityPerformPress) { return onPress != nil }
        return super.isAccessibilitySelectorAllowed(selector)
    }
}

extension NSView {
    /// A part of this view, counted the way elements of VoiceOver are.
    public func placeOnScreen(_ area: CGRect) -> CGRect {
        guard let window else { return .zero }
        return window.convertToScreen(convert(area, to: nil))
    }
}
