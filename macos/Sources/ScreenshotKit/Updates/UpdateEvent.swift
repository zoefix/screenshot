import Foundation

public struct ReleaseInfo: Codable, Sendable, Equatable {
    public var version: String
    public var title: String
    /// Markdown.
    public var notes: String
    public var page: URL
    public var publishedAt: Date?
    public var archive: URL
    public var archiveSize: Int
    public var checksums: URL

    public init(version: String, title: String, notes: String, page: URL, publishedAt: Date?, archive: URL, archiveSize: Int, checksums: URL) {
        self.version = version
        self.title = title
        self.notes = notes
        self.page = page
        self.publishedAt = publishedAt
        self.archive = archive
        self.archiveSize = archiveSize
        self.checksums = checksums
    }
}

/// Why an update could not be found or installed. Each has a text `update.failed.<rawValue>` that says what to do.
public enum UpdateFailure: String, Codable, Sendable, CaseIterable {
    case offline, rateLimited, server, download, checksum, archive, signature, version, diskSpace, notWritable, unknown
}

/// What `screenshot-updater` prints, one JSON object per line.
public enum UpdateEvent: Codable, Sendable, Equatable {
    case checking
    case upToDate
    case available(ReleaseInfo)
    case downloading(fraction: Double)
    case verifying
    case installing
    case relaunching
    /// `detail` is for the log and the "copy details" button, never the only explanation.
    case failed(UpdateFailure, detail: String)
}
