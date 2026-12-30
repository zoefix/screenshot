import CScreenshotCore
import Foundation

/// Puts pictures of an area that scrolls together to one long image. Its pixels are in a file, not in memory.
/// Only one thread may use it at a time.
public final class Stitcher {
    public enum Result: Sendable {
        /// There was something new at the end.
        case appended
        /// Nothing moved, or it went back over what is there already.
        case unchanged
        /// Nothing overlaps for certain. The picture was left out, and the next ones may fit again.
        case lost
        /// The image has reached its greatest length, or the disk is full.
        case full
    }

    public struct Step: Sendable, Equatable {
        public var result: Result
        /// Of the long image so far, in pixels along the direction of scrolling.
        public var length: Int
        /// Where the last picture that fitted begins in it.
        public var position: Int
    }

    private let handle: OpaquePointer
    private var isFinished = false

    /// `file` is an empty file that belongs to the stitcher from now on and vanishes with it. All pictures have the
    /// given size. `scale` is the number of pixels per point.
    public init(file: URL, width: Int, height: Int, isHorizontal: Bool, scale: Double) throws {
        let handle = file.withUnsafeFileSystemRepresentation { path in
            sc_stitcher_create(path, width, height, isHorizontal, scale)
        }
        guard let handle else { throw CoreError.invalidArgument }
        self.handle = handle
    }

    deinit { sc_stitcher_free(handle) }

    public func add(_ picture: PixelImage) throws -> Step {
        guard !isFinished else { throw CoreError.invalidArgument }
        var picture = picture.core, step = ScStitchStep()
        try CoreError.check(sc_stitcher_add(handle, &picture, &step))
        let result: Result = switch step.result {
        case SC_STITCH_APPENDED: .appended
        case SC_STITCH_UNCHANGED: .unchanged
        case SC_STITCH_LOST: .lost
        default: .full
        }
        return Step(result: result, length: step.length, position: step.position)
    }

    /// Lends the long image as it is so far, which is complete after every picture. It is valid only inside `body`.
    public func read<Value>(_ body: (PixelImage) throws -> Value) throws -> Value {
        var image = ScImage()
        try CoreError.check(sc_stitcher_finish(handle, &image))
        guard let data = image.data else { throw CoreError.invalidArgument }
        return try withExtendedLifetime(self) {
            try body(PixelImage(
                data: UnsafeRawPointer(data), width: image.width, height: image.height, stride: image.stride))
        }
    }

    /// Lends the finished image, as often as somebody wants it. After the first time no more pictures can be added.
    public func finish<Value>(_ body: (PixelImage) throws -> Value) throws -> Value {
        isFinished = true
        return try read(body)
    }
}
