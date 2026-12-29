import Foundation
import ScreenshotKit
@testable import UpdaterKit

/// A folder that vanishes with the suite that made it.
final class TemporaryFolder: Sendable {
    let url = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString, directoryHint: .isDirectory)

    init() throws {
        try FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
    }

    deinit {
        try? FileManager.default.removeItem(at: url)
    }

    @discardableResult
    func write(_ content: Data, to path: String, permissions: Int = 0o644) throws -> URL {
        let file = url.appending(path: path)
        try FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
        try content.write(to: file)
        try FileManager.default.setAttributes([.posixPermissions: permissions], ofItemAtPath: file.path)
        return file
    }

    /// An app that says the right things about itself. Its program is a system tool, so that it can be signed.
    func makeApp(
        identifier: String = AppIdentity.bundleID, version: String, minimumSystem: String = "26.0"
    ) throws -> URL {
        let information = [
            "CFBundleIdentifier": identifier, "CFBundleShortVersionString": version, "CFBundlePackageType": "APPL",
            "CFBundleExecutable": "Screenshot", "LSMinimumSystemVersion": minimumSystem,
        ]
        let program = try Data(contentsOf: URL(filePath: "/usr/bin/true"))
        try write(PropertyListEncoder().encode(information), to: "app/Screenshot.app/Contents/Info.plist")
        try write(program, to: "app/Screenshot.app/Contents/MacOS/Screenshot", permissions: 0o755)
        try write(Data("{}".utf8), to: "app/Screenshot.app/Contents/Resources/texts.json")
        return url.appending(path: "app/Screenshot.app", directoryHint: .isDirectory)
    }
}

/// Runs a system tool and returns its exit status. Blocks no thread meanwhile: all tests together have only as many as
/// the Mac has cores, and once each of them waits like this nothing goes on.
@discardableResult
func run(_ tool: String, _ arguments: String...) async throws -> Int32 {
    let process = Process()
    process.executableURL = URL(filePath: tool)
    process.arguments = arguments
    process.standardOutput = FileHandle.nullDevice
    process.standardError = FileHandle.nullDevice
    return try await withCheckedThrowingContinuation { continuation in
        process.terminationHandler = { continuation.resume(returning: $0.terminationStatus) }
        do {
            try process.run()
        } catch {
            process.terminationHandler = nil
            continuation.resume(throwing: error)
        }
    }
}

func release(
    version: String = "2.0.0", archive: String = "https://github.com/a/Screenshot-macOS.zip", size: Int = 1000,
    checksums: String = "https://github.com/a/SHA256SUMS.txt"
) -> ReleaseInfo {
    ReleaseInfo(
        version: version, title: "Screenshot \(version)", notes: "- New", page: AppIdentity.repositoryURL,
        publishedAt: nil, archive: URL(string: archive)!, archiveSize: size, checksums: URL(string: checksums)!)
}
