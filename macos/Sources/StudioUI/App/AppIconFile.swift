import AppKit
import ScreenshotKit

/// The icon of the whole app. Studio has a plain copy of it. All of its looks take two megabytes, so only the app around Studio has them, and
/// drawing them is up to a service of the system that may take its time, or be out of order. No window waits for that.
enum AppIconFile {
    static let plain = Bundle.main.url(forResource: "Screenshot", withExtension: "icns").flatMap(NSImage.init(contentsOf:))

    /// Calls `show` as soon as the system has drawn it, `side` points wide.
    static func load(_ side: CGFloat, _ show: @escaping @MainActor @Sendable (NSImage) -> Void) {
        let path = AppIdentity.appBundle.bundlePath
        DispatchQueue.global(qos: .userInitiated).async {
            var area = CGRect(x: 0, y: 0, width: 2 * side, height: 2 * side)
            guard let picture = NSWorkspace.shared.icon(forFile: path).cgImage(forProposedRect: &area, context: nil, hints: nil) else { return }
            DispatchQueue.main.async { show(NSImage(cgImage: picture, size: NSSize(width: side, height: side))) }
        }
    }
}
