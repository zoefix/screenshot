import Foundation

public enum AppLanguage: String, CaseIterable, PreferenceValue {
    case system
    case traditionalChinese = "zh-Hant"
    case simplifiedChinese = "zh-Hans"
    case english = "en"
    case japanese = "ja"
}

public enum OutputStyle: String, CaseIterable, PreferenceValue {
    /// Rounded corners and a shadow on real transparency.
    case transparent
    /// The same on a backdrop, for apps that turn images into JPEG.
    case backdrop
    /// The pixels as they were on screen.
    case plain
}

public enum ShadowChoice: String, CaseIterable, PreferenceValue {
    case system, soft, none
}

public enum BackdropChoice: String, CaseIterable, PreferenceValue {
    case dawn, dusk, mist, graphite, paper, wallpaper, solid
}

public enum ImageFormat: String, CaseIterable, PreferenceValue {
    case png, jpeg, heic, avif, webp, tiff, pdf

    public var fileExtension: String { self == .jpeg ? "jpg" : rawValue }
    public var hasQuality: Bool { [.jpeg, .heic, .avif, .webp].contains(self) }
    public var hasTransparency: Bool { self != .jpeg }
}

public enum ImageScale: String, CaseIterable, PreferenceValue {
    /// As many pixels as the screen has.
    case native
    /// One pixel per point.
    case single
}

public enum ColorProfile: String, CaseIterable, PreferenceValue {
    /// Looks right in apps that ignore color profiles.
    case srgb
    /// Keeps the full gamut of the display.
    case display
}

public enum ColorFormat: String, CaseIterable, PreferenceValue {
    case hex, rgb, oklch
}

public enum ThumbnailSide: String, CaseIterable, PreferenceValue {
    case right, left
}
