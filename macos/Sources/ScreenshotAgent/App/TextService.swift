import AppKit
import ScreenshotKit

/// Reads images for the context menus of the Finder and of every other app. `NSServices` in Info.plist describes it.
final class TextService: NSObject {
    private let opener: ImageOpener

    init(_ opener: ImageOpener) { self.opener = opener }

    @objc(readText:userData:error:)
    func readText(_ board: NSPasteboard, userData: String?, error: AutoreleasingUnsafeMutablePointer<NSString?>) {
        if !opener.open(board, for: .read) { error.pointee = L("open.nothing") as NSString }
    }
}
