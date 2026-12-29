import ScreenshotKit

nonisolated extension ImageFormat {
    var displayName: String { self == .webp ? "WebP" : rawValue.uppercased() }
}
