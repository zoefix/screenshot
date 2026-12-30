import CScreenshotCore

/// Makes a GIF, WebP or APNG of pictures that follow each other. It repeats forever. Only what changes from picture to
/// picture is in the file. Every call blocks and keeps several processor cores busy meanwhile, and only one thread may
/// use it at a time.
public final class AnimationEncoder {
    public enum Format: Sendable {
        case gif, webp
        /// Without any losses, so the quality has no meaning.
        case apng
    }

    /// Gives the closure an address, which is all that C can keep.
    private final class Output {
        let write: (UnsafeRawBufferPointer) -> Bool

        init(_ write: @escaping (UnsafeRawBufferPointer) -> Bool) { self.write = write }
    }

    private let handle: OpaquePointer
    private let output: Output

    /// `quality` goes from 0 to 1. `write` gets the file piece by piece, always during a call and on its thread. It
    /// returns false when it cannot keep the bytes, which ends the animation.
    public init(
        _ format: Format, width: Int, height: Int, quality: Double, write: @escaping (UnsafeRawBufferPointer) -> Bool
    ) throws {
        let output = Output(write)
        let handle = sc_animation_create(
            format.core, width, height, quality,
            { context, bytes, length in
                guard let context else { return false }
                let output = Unmanaged<Output>.fromOpaque(context).takeUnretainedValue()
                return output.write(UnsafeRawBufferPointer(UnsafeBufferPointer(start: bytes, count: length)))
            },
            Unmanaged.passUnretained(output).toOpaque())
        guard let handle else { throw CoreError.invalidArgument }
        self.handle = handle
        self.output = output
    }

    deinit { sc_animation_free(handle) }

    /// Adds a picture of the given size in sRGB that is to stay for some milliseconds.
    public func add(_ picture: PixelImage, milliseconds: Int) throws {
        guard let milliseconds = UInt32(exactly: milliseconds) else { throw CoreError.invalidArgument }
        var picture = picture.core
        try CoreError.check(sc_animation_add(handle, &picture, milliseconds))
    }

    /// Writes what is left. Throws when there is no picture. Nothing can be added afterwards.
    public func finish() throws {
        try CoreError.check(sc_animation_finish(handle))
    }
}

extension AnimationEncoder.Format {
    fileprivate var core: Int32 {
        switch self {
        case .gif: SC_ANIMATION_GIF
        case .webp: SC_ANIMATION_WEBP
        case .apng: SC_ANIMATION_APNG
        }
    }
}
