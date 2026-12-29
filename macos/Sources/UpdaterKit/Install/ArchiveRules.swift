import Foundation

extension ZipListing {
    private static let mostEntries = 20_000
    private static let mostBytes = 1 << 30

    var unpackedSize: Int { entries.reduce(0) { $0 + $1.size } }

    /// Unpacking may only create files inside `folder`: no absolute paths, no way up, nothing written through a link.
    func check(everythingIsIn folder: String) throws {
        guard !entries.isEmpty, entries.count <= Self.mostEntries, unpackedSize <= Self.mostBytes else {
            throw UpdateError(.archive, "The archive has \(entries.count) files and \(unpackedSize) bytes")
        }
        guard entries.allSatisfy({ Self.isPath($0.path, in: folder) }) else {
            throw UpdateError(.archive, "The archive has files outside the app")
        }
        let paths = entries.map { Self.folded($0.path) }
        guard Set(paths).count == paths.count else {
            throw UpdateError(.archive, "The archive has two files of the same name")
        }
        let links = Set(zip(entries, paths).filter { $0.0.isLink }.map { $0.1 })
        let hasFileBehindLink = !links.isEmpty && paths.contains { path in
            let names = path.split(separator: "/")
            return names.indices.dropFirst().contains { links.contains(names[..<$0].joined(separator: "/")) }
        }
        if hasFileBehindLink { throw UpdateError(.archive, "The archive writes through a link") }
    }

    private static func isPath(_ path: String, in folder: String) -> Bool {
        let parts = path.split(separator: "/", omittingEmptySubsequences: false)
        let names = path.hasSuffix("/") ? parts.dropLast() : parts[...]
        return names.first == Substring(folder) && names.allSatisfy { name in
            !name.isEmpty && name != "." && name != ".."
                && !name.unicodeScalars.contains { $0.value < 0x20 || $0.value == 0x7F || $0 == "\\" }
        }
    }

    /// The file system tells names apart neither by case nor by the way accents are written.
    private static func folded(_ path: String) -> String {
        let name = path.hasSuffix("/") ? String(path.dropLast()) : path
        return name.precomposedStringWithCanonicalMapping.lowercased()
    }
}
