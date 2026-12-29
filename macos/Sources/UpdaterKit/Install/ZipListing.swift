import Foundation

/// What a zip archive would unpack, read without unpacking it.
///
/// Understands exactly what `ditto` writes and refuses everything else. A zip names each file twice, in a header in
/// front of its data and in the directory at the end; both have to agree and nothing may hide between the files, so
/// the names checked here are the names that end up on disk.
struct ZipListing: Equatable, Sendable {
    struct Entry: Equatable, Sendable {
        let path: String
        let size: Int
        let isLink: Bool
    }

    let entries: [Entry]

    init(contentsOf file: URL) throws {
        let archive: Data
        do {
            archive = try Data(contentsOf: file, options: .alwaysMapped)
        } catch {
            throw UpdateError(.archive, "Reading the archive", error)
        }
        try self.init(archive)
    }

    init(_ archive: Data) throws {
        entries = try archive.withUnsafeBytes { try Self.entries(of: Reader(bytes: $0)) }
    }

    private static func entries(of reader: Reader) throws -> [Entry] {
        let end = reader.bytes.count - 22
        guard try reader.number(at: end, bytes: 4) == 0x0605_4B50, try reader.number(at: end + 20, bytes: 2) == 0 else {
            throw Reader.malformed
        }
        let count = try reader.number(at: end + 10, bytes: 2)
        let start = try reader.number(at: end + 16, bytes: 4)
        guard try start + reader.number(at: end + 12, bytes: 4) == end else { throw Reader.malformed }

        var entries: [Entry] = []
        var position = start
        var dataPosition = 0
        for _ in 0..<count {
            let header = try DirectoryHeader(reader, at: position)
            guard header.offset == dataPosition else { throw Reader.malformed }
            dataPosition = try reader.endOfFile(at: dataPosition, named: header)
            position = header.end
            guard let path = String(bytes: header.name, encoding: .utf8) else { throw Reader.malformed }
            entries.append(Entry(path: path, size: header.size, isLink: header.isLink))
        }
        guard position == end, dataPosition == start else { throw Reader.malformed }
        return entries
    }
}

private struct DirectoryHeader {
    let hasTrailer: Bool
    let packedSize: Int
    let size: Int
    let isLink: Bool
    let offset: Int
    let name: UnsafeRawBufferPointer.SubSequence
    let end: Int

    init(_ reader: Reader, at position: Int) throws {
        guard try reader.number(at: position, bytes: 4) == 0x0201_4B50 else { throw Reader.malformed }
        hasTrailer = try reader.number(at: position + 8, bytes: 2) & 8 != 0
        packedSize = try reader.number(at: position + 20, bytes: 4)
        size = try reader.number(at: position + 24, bytes: 4)
        let nameLength = try reader.number(at: position + 28, bytes: 2)
        let extraLength = try reader.number(at: position + 30, bytes: 2)
        let commentLength = try reader.number(at: position + 32, bytes: 2)
        let isUnix = try reader.number(at: position + 5, bytes: 1) == 3
        let mode = try reader.number(at: position + 40, bytes: 2)
        isLink = isUnix && mode & Int(S_IFMT) == Int(S_IFLNK)
        offset = try reader.number(at: position + 42, bytes: 4)
        name = try reader.slice(at: position + 46, count: nameLength)
        end = position + 46 + nameLength + extraLength + commentLength
    }
}

private struct Reader {
    static let malformed = UpdateError(.archive, "The archive is damaged or not one of ours")

    let bytes: UnsafeRawBufferPointer

    /// Little endian.
    func number(at offset: Int, bytes count: Int) throws -> Int {
        try slice(at: offset, count: count).reversed().reduce(0) { $0 << 8 | Int($1) }
    }

    func slice(at offset: Int, count: Int) throws -> UnsafeRawBufferPointer.SubSequence {
        guard offset >= 0, offset + count <= bytes.count else { throw Self.malformed }
        return bytes[offset..<(offset + count)]
    }

    /// Checks the header in front of a file's data against the directory and returns where the next one has to start.
    func endOfFile(at position: Int, named header: DirectoryHeader) throws -> Int {
        guard try number(at: position, bytes: 4) == 0x0403_4B50,
              try (number(at: position + 6, bytes: 2) & 8 != 0) == header.hasTrailer,
              try header.hasTrailer || number(at: position + 18, bytes: 4) == header.packedSize
        else { throw Self.malformed }
        let nameLength = try number(at: position + 26, bytes: 2)
        let extraLength = try number(at: position + 28, bytes: 2)
        guard try slice(at: position + 30, count: nameLength).elementsEqual(header.name) else { throw Self.malformed }
        let end = position + 30 + nameLength + extraLength + header.packedSize
        guard header.hasTrailer else { return end }
        guard try number(at: end, bytes: 4) == 0x0807_4B50 else { throw Self.malformed }
        return end + 16
    }
}
