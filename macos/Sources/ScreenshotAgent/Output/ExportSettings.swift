import Foundation
import ScreenshotKit

/// The preferences an export depends on, read once so a change halfway through cannot mix two of them.
nonisolated struct ExportSettings: Sendable {
    var look: OutputLook
    var format: ImageFormat
    var quality: Double
    var scale: ImageScale
    var colorProfile: ColorProfile

    @MainActor
    init(_ preferences: Preferences, style: OutputStyle) {
        look = OutputLook(preferences: preferences, style: style)
        format = preferences[Key.imageFormat]
        quality = preferences[Key.imageQuality].clamped(to: 0.1...1)
        scale = preferences[Key.imageScale]
        colorProfile = preferences[Key.colorProfile]
    }
}
