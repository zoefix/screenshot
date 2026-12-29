import Foundation
import ScreenshotCore
import ScreenshotKit

/// Names files after the user's template and puts them where the user wants them.
nonisolated struct FileSaver: Sendable {
    enum Kind: String, Sendable { case selection, window, display }

    struct Context: Sendable {
        var date: Date
        var appName: String?
        var width: Int
        var height: Int
        var kind: Kind
    }

    var folder: URL
    var template: String
    var folderPerApp: Bool

    @MainActor
    init(_ preferences: Preferences) {
        let path = preferences[Key.saveFolder]
        folder = path.isEmpty ? AppPaths.defaultSaveFolder : URL(filePath: (path as NSString).expandingTildeInPath, directoryHint: .isDirectory)
        let chosen = preferences[Key.fileNameTemplate]
        template = chosen.isEmpty ? L("file.defaultTemplate") : chosen
        folderPerApp = preferences[Key.folderPerApp]
    }

    func name(for context: Context, number: Int = 1) -> String {
        let parts = Calendar.current.dateComponents([.year, .month, .day, .hour, .minute, .second], from: context.date)
        return renderFileName(template: template, context: FileNameContext(
            date: String(format: "%04d-%02d-%02d", parts.year ?? 0, parts.month ?? 0, parts.day ?? 0),
            time: String(format: "%02d.%02d.%02d", parts.hour ?? 0, parts.minute ?? 0, parts.second ?? 0),
            app: context.appName, window: nil, width: UInt32(clamping: context.width), height: UInt32(clamping: context.height),
            number: UInt32(clamping: number)))
    }

    /// Never overwrites: a taken name gets a number.
    func save(_ data: Data, format: ImageFormat, context: Context) throws -> URL {
        var target = folder
        if folderPerApp, let app = context.appName {
            let name = renderFileName(template: "{app}", context: FileNameContext(date: "", time: "", app: app, window: nil, width: 0, height: 0, number: 1))
            target.append(path: name, directoryHint: .isDirectory)
        }
        try FileManager.default.createDirectory(at: target, withIntermediateDirectories: true)
        let base = name(for: context)
        for number in 1...9999 {
            let file = target.appending(path: number == 1 ? base : "\(base) \(number)").appendingPathExtension(format.fileExtension)
            do {
                try data.write(to: file, options: [.withoutOverwriting])
                Self.markAsScreenshot(file, kind: context.kind)
                return file
            } catch CocoaError.fileWriteFileExists {
                continue
            }
        }
        throw CocoaError(.fileWriteFileExists)
    }

    /// The marks the system's own screenshots carry, so Spotlight and Photos recognize ours.
    static func markAsScreenshot(_ file: URL, kind: Kind) {
        let marks: [(String, Any)] = [("kMDItemIsScreenCapture", true), ("kMDItemScreenCaptureType", kind.rawValue)]
        for (name, value) in marks {
            guard let data = try? PropertyListSerialization.data(fromPropertyList: value, format: .binary, options: 0) else { continue }
            _ = data.withUnsafeBytes { setxattr(file.path, "com.apple.metadata:" + name, $0.baseAddress, $0.count, 0, 0) }
        }
    }
}
