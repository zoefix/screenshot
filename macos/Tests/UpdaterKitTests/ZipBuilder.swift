import Foundation

/// Builds zip archives byte by byte, laid out like the ones `ditto` writes, or with something wrong on purpose.
struct ZipBuilder {
    struct File {
        var path: String
        var content = Data()
        var mode: UInt32 = 0o100_644
        /// What the header in front of the data says, when that is something else.
        var pathInFront: String?

        static func link(_ path: String, to target: String) -> File {
            File(path: path, content: Data(target.utf8), mode: 0o120_755)
        }
    }

    var files: [File]
    /// Bytes between the last file and the directory.
    var stowaway = Data()
    var comment = ""

    init(_ files: [File]) {
        self.files = files
    }

    init(_ paths: String...) {
        files = paths.map { File(path: $0) }
    }

    var archive: Data {
        var archive = Data(), directory = Data()
        for file in files {
            let offset = UInt32(archive.count), size = UInt32(file.content.count)
            let hasTrailer = size > 0
            let name = Data(file.path.utf8), nameInFront = Data((file.pathInFront ?? file.path).utf8)

            archive.add(0x0403_4B50, bytes: 4)
            archive.add(20, bytes: 2)
            archive.add(hasTrailer ? 8 : 0, bytes: 2)
            archive.add(0, bytes: 18)
            archive.add(UInt32(nameInFront.count), bytes: 2)
            archive.add(0, bytes: 2)
            archive.append(nameInFront)
            archive.append(file.content)
            if hasTrailer {
                archive.add(0x0807_4B50, bytes: 4)
                archive.add(0, bytes: 4)
                archive.add(size, bytes: 4)
                archive.add(size, bytes: 4)
            }

            directory.add(0x0201_4B50, bytes: 4)
            directory.add(0x0315, bytes: 2)
            directory.add(20, bytes: 2)
            directory.add(hasTrailer ? 8 : 0, bytes: 2)
            directory.add(0, bytes: 10)
            directory.add(size, bytes: 4)
            directory.add(size, bytes: 4)
            directory.add(UInt32(name.count), bytes: 2)
            directory.add(0, bytes: 8)
            directory.add(file.mode << 16, bytes: 4)
            directory.add(offset, bytes: 4)
            directory.append(name)
        }
        archive.append(stowaway)

        let start = UInt32(archive.count)
        archive.append(directory)
        archive.add(0x0605_4B50, bytes: 4)
        archive.add(0, bytes: 4)
        archive.add(UInt32(files.count), bytes: 2)
        archive.add(UInt32(files.count), bytes: 2)
        archive.add(UInt32(directory.count), bytes: 4)
        archive.add(start, bytes: 4)
        archive.add(UInt32(comment.utf8.count), bytes: 2)
        archive.append(Data(comment.utf8))
        return archive
    }
}

extension Data {
    /// Little endian, filled up with zeros.
    fileprivate mutating func add(_ value: UInt32, bytes count: Int) {
        for index in 0..<count { append(index < 4 ? UInt8(value >> (8 * UInt32(index)) & 0xFF) : 0) }
    }
}
