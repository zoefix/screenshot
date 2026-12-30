import Foundation
import ScreenshotCore
import ScreenshotKit

/// Names files after the user's template and puts them where the user wants them.
public struct FileSaver: Sendable {
    public enum Kind: String, Codable, Sendable { case selection, window, display, recording }

    public struct Context: Sendable {
        public var date: Date
        public var appName: String?
        public var width: Int
        public var height: Int
        public var kind: Kind

        public init(date: Date, appName: String?, width: Int, height: Int, kind: Kind) {
            self.date = date
            self.appName = appName
            self.width = width
            self.height = height
            self.kind = kind
        }
    }

    public var folder: URL
    public var template: String
    public var folderPerApp: Bool

    @MainActor
    public static func folder(_ preferences: Preferences) -> URL {
        let path = preferences[Key.saveFolder]
        return path.isEmpty ? AppPaths.defaultSaveFolder : URL(filePath: (path as NSString).expandingTildeInPath, directoryHint: .isDirectory)
    }

    @MainActor
    public init(_ preferences: Preferences) {
        folder = Self.folder(preferences)
        let chosen = preferences[Key.fileNameTemplate]
        template = chosen.isEmpty ? L("file.defaultTemplate") : chosen
        folderPerApp = preferences[Key.folderPerApp]
    }

    public func name(for context: Context, number: Int = 1) -> String {
        let parts = Calendar.current.dateComponents([.year, .month, .day, .hour, .minute, .second], from: context.date)
        // The usual name says what it is. A template of the user stays as it is.
        let isUsual = template == L("file.defaultTemplate")
        return renderFileName(template: isUsual && context.kind == .recording ? L("file.defaultRecordingTemplate") : template, context: FileNameContext(
            date: String(format: "%04d-%02d-%02d", parts.year ?? 0, parts.month ?? 0, parts.day ?? 0),
            time: String(format: "%02d.%02d.%02d", parts.hour ?? 0, parts.minute ?? 0, parts.second ?? 0),
            app: context.appName, window: nil, width: UInt32(clamping: context.width), height: UInt32(clamping: context.height),
            number: UInt32(clamping: number)))
    }

    /// Never overwrites: a taken name gets a number.
    public func save(_ data: Data, format: ImageFormat, context: Context) throws -> URL {
        try place(context, format.fileExtension) { try data.write(to: $0, options: [.withoutOverwriting]) }
    }

    /// Moves a finished file into the user's folder.
    public func take(_ file: URL, context: Context) throws -> URL {
        try place(context, file.pathExtension) { try FileManager.default.moveItem(at: file, to: $0) }
    }

    private func place(_ context: Context, _ fileExtension: String, _ put: (URL) throws -> Void) throws -> URL {
        var target = folder
        if folderPerApp, let app = context.appName {
            let name = renderFileName(template: "{app}", context: FileNameContext(date: "", time: "", app: app, window: nil, width: 0, height: 0, number: 1))
            target.append(path: name, directoryHint: .isDirectory)
        }
        try FileManager.default.createDirectory(at: target, withIntermediateDirectories: true)
        let base = name(for: context)
        for number in 1...9999 {
            let file = target.appending(path: number == 1 ? base : "\(base) \(number)").appendingPathExtension(fileExtension)
            do {
                try put(file)
                if context.kind != .recording { Self.markAsScreenshot(file, kind: context.kind) }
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
