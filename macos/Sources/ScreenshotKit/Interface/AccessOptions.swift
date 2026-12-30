import AppKit

/// What the user has set under Accessibility in System Settings, as far as it changes what this app shows.
public struct AccessOptions: Equatable, Sendable {
    /// Nothing flies, grows or blinks. It may fade.
    public var isCalm = false
    /// Lines and symbols are stronger.
    public var isContrasting = false
    /// Nothing shines through.
    public var isSolid = false
    /// No color tells anything that nothing else tells.
    public var isColorless = false
    /// VoiceOver or Switch Control is in use, and with them it takes longer to get anywhere.
    public var needsTime = false

    /// In place of the real ones. For tests, which run side by side.
    @TaskLocal public static var pretended: AccessOptions? = nil

    public init(isCalm: Bool = false, isContrasting: Bool = false, isSolid: Bool = false, isColorless: Bool = false, needsTime: Bool = false) {
        self.isCalm = isCalm
        self.isContrasting = isContrasting
        self.isSolid = isSolid
        self.isColorless = isColorless
        self.needsTime = needsTime
    }

    @MainActor public static var current: AccessOptions {
        if let pretended { return pretended }
        let workspace = NSWorkspace.shared
        return AccessOptions(
            isCalm: workspace.accessibilityDisplayShouldReduceMotion, isContrasting: workspace.accessibilityDisplayShouldIncreaseContrast,
            isSolid: workspace.accessibilityDisplayShouldReduceTransparency,
            isColorless: workspace.accessibilityDisplayShouldDifferentiateWithoutColor,
            needsTime: workspace.isVoiceOverEnabled || workspace.isSwitchControlEnabled)
    }

    /// For how many seconds something stays that goes away by itself.
    public func patience(_ seconds: Double) -> Double { needsTime ? max(seconds, 60) : seconds }
}
