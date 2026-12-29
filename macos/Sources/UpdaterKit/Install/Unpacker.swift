import Foundation

enum Unpacker {
    /// Unpacks the archive of a release after looking at everything in it.
    static func unpack(in workspace: Workspace) async throws {
        let listing = try ZipListing(contentsOf: workspace.archive)
        try listing.check(everythingIsIn: Workspace.appName)
        try workspace.requireSpace(for: listing.unpackedSize)

        let status = try await run("/usr/bin/ditto", ["-x", "-k", workspace.archive.path, workspace.unpacked.path])
        guard status == 0 else { throw UpdateError(.archive, "ditto ended with status \(status)") }
        let contents = try? FileManager.default.contentsOfDirectory(atPath: workspace.unpacked.path)
        guard contents == [Workspace.appName] else { throw UpdateError(.archive, "The archive held something else") }
    }

    /// Arguments are passed as they are, no shell is involved.
    private static func run(_ tool: String, _ arguments: [String]) async throws -> Int32 {
        let process = Process()
        process.executableURL = URL(filePath: tool)
        process.arguments = arguments
        process.environment = [:]
        process.standardInput = FileHandle.nullDevice
        process.standardOutput = FileHandle.nullDevice
        process.standardError = FileHandle.nullDevice
        return try await withCheckedThrowingContinuation { continuation in
            process.terminationHandler = { continuation.resume(returning: $0.terminationStatus) }
            do {
                try process.run()
            } catch {
                process.terminationHandler = nil
                continuation.resume(throwing: UpdateError(.unknown, "Starting ditto", error))
            }
        }
    }
}
