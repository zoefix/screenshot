import Foundation

/// What an app says about itself in its Info.plist.
struct BundleInfo: Decodable, Equatable, Sendable {
    let identifier: String
    let version: String
    let type: String
    let minimumSystem: String

    private enum CodingKeys: String, CodingKey {
        case identifier = "CFBundleIdentifier"
        case version = "CFBundleShortVersionString"
        case type = "CFBundlePackageType"
        case minimumSystem = "LSMinimumSystemVersion"
    }

    init(of app: URL) throws {
        let file = app.appending(path: "Contents/Info.plist")
        do {
            let values = try file.resourceValues(forKeys: [.isRegularFileKey, .fileSizeKey])
            guard values.isRegularFile == true, let size = values.fileSize, size <= 1 << 20 else {
                throw UpdateError(.archive, "The app has no usable Info.plist")
            }
            self = try PropertyListDecoder().decode(BundleInfo.self, from: Data(contentsOf: file))
        } catch let error as UpdateError {
            throw error
        } catch {
            throw UpdateError(.archive, "Reading Info.plist", error)
        }
    }

    /// A later version may need a later system than the one this Mac has.
    var runsOnThisSystem: Bool {
        let parts = minimumSystem.split(separator: ".", omittingEmptySubsequences: false)
        let numbers = parts.compactMap { Int($0) }
        guard numbers.count == parts.count, (1...3).contains(parts.count) else { return false }
        let padded = numbers + [0, 0]
        return ProcessInfo.processInfo.isOperatingSystemAtLeast(
            OperatingSystemVersion(majorVersion: padded[0], minorVersion: padded[1], patchVersion: padded[2]))
    }
}
