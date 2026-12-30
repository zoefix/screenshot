import Darwin
import Foundation
import ScreenshotCore

/// Room for the pixels of a large image, in a file without a name. The system keeps in memory what is in use of it, so
/// the process does not grow with the image.
final class PixelFile {
    let bytes: UnsafeMutableRawPointer
    let width: Int
    let height: Int
    var stride: Int { width * 4 }
    var image: PixelImage { PixelImage(data: bytes, width: width, height: height, stride: stride) }

    private let length: Int

    /// All of it is black and transparent.
    init(width: Int, height: Int) throws {
        guard (1...PixelLimits.longestSide).contains(width), (1...PixelLimits.longestSide).contains(height) else {
            throw EncoderError.tooLarge
        }
        let length = width * 4 * height
        let file = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString)
        let descriptor = file.withUnsafeFileSystemRepresentation { path in
            path.map { Darwin.open($0, O_RDWR | O_CREAT | O_EXCL | O_CLOEXEC, 0o600) } ?? -1
        }
        guard descriptor >= 0 else { throw EncoderError.failed }
        defer { close(descriptor) }
        // From here on only this process can get at it, and it ends with the last user.
        try FileManager.default.removeItem(at: file)

        // A page that finds no place on the disk later on would end the process.
        var room = fstore_t(
            fst_flags: UInt32(F_ALLOCATEALL), fst_posmode: F_PEOFPOSMODE, fst_offset: 0, fst_length: off_t(length),
            fst_bytesalloc: 0)
        if fcntl(descriptor, F_PREALLOCATE, &room) == -1, errno == ENOSPC { throw EncoderError.noSpace }
        guard ftruncate(descriptor, off_t(length)) == 0,
              let bytes = mmap(nil, length, PROT_READ | PROT_WRITE, MAP_SHARED, descriptor, 0), bytes != MAP_FAILED
        else { throw EncoderError.failed }
        self.bytes = bytes
        self.width = width
        self.height = height
        self.length = length
    }

    deinit { munmap(bytes, length) }
}
