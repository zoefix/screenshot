import AVFoundation
import ScreenshotCore
import ScreenshotKit

/// Turns what is left of a movie into a GIF, WebP or APNG, picture by picture.
struct AnimationWriter {
    private static let usualRate = 15, highestRate = 50

    let source: MovieSource
    let job: MovieJob
    let wallpaper: Bitmap?
    let file: URL
    let progress: @Sendable (Double) -> Void

    func write() async throws {
        let size = Self.size(source.size(job), width: job.width), rate = Double(min(max(job.framesPerSecond ?? Self.usualRate, 1), Self.highestRate))
        guard FileManager.default.createFile(atPath: file.path, contents: nil, attributes: [.posixPermissions: 0o600]) else { throw MovieError.failed }
        let handle = try FileHandle(forWritingTo: file)
        defer { try? handle.close() }
        let encoder = try AnimationEncoder(job.format.animation, width: size.width, height: size.height, quality: job.quality) { bytes in
            (try? handle.write(contentsOf: Data(bytes))) != nil
        }
        let change = try change(size)
        let (reader, provider) = try source.pictures(), length = source.duration.seconds
        var ticks = PictureTicks(rate: rate), waiting: CVReadOnlyPixelBuffer?
        func add(_ picture: CVReadOnlyPixelBuffer, for milliseconds: Int) throws {
            try picture.withUnsafeBuffer { buffer in try Self.lend(try change(buffer)) { try encoder.add($0, milliseconds: milliseconds) } }
        }
        while let sample = try await provider.next() {
            try Task.checkCancellation()
            guard let picture = CMReadySampleBuffer<CVReadOnlyPixelBuffer>(sample)?.content else { continue }
            let time = sample.presentationTimeStamp.seconds
            if let shown = ticks.next(at: time), let waiting { try add(waiting, for: shown) }
            waiting = picture
            progress(min(max(time / length, 0), 1))
        }
        guard let waiting else { throw MovieError.badInput }
        try add(waiting, for: ticks.last(until: length))
        try encoder.finish()
        withExtendedLifetime(reader) {}
    }

    private func change(_ size: (width: Int, height: Int)) throws -> (CVPixelBuffer) throws -> CVPixelBuffer {
        guard let look = job.look else {
            let scaler = try PictureScaler(width: size.width, height: size.height, pixelFormat: kCVPixelFormatType_32BGRA, crop: source.crop)
            return { try scaler.scaled($0) }
        }
        let stage = try PictureStage(
            picture: source.pictureSize, crop: source.crop, look: look, scale: job.scale, wallpaper: wallpaper, size: size,
            isOpaque: !job.format.hasTransparency)
        return { try stage.staged($0) }
    }

    static func size(_ source: (width: Int, height: Int), width: Int?) -> (width: Int, height: Int) {
        let scale = min(1, Double(max(width ?? source.width, 1)) / Double(source.width))
        return (max(Int((Double(source.width) * scale).rounded()), 1), max(Int((Double(source.height) * scale).rounded()), 1))
    }

    private static func lend(_ picture: CVPixelBuffer, _ body: (PixelImage) throws -> Void) throws {
        CVPixelBufferLockBaseAddress(picture, .readOnly)
        defer { CVPixelBufferUnlockBaseAddress(picture, .readOnly) }
        guard let data = CVPixelBufferGetBaseAddress(picture) else { throw MovieError.failed }
        try body(PixelImage(
            data: UnsafeRawPointer(data), width: CVPixelBufferGetWidth(picture), height: CVPixelBufferGetHeight(picture),
            stride: CVPixelBufferGetBytesPerRow(picture)))
    }
}

/// Brings pictures that come at any time into an even rhythm. A picture that stays for several beats is one picture.
struct PictureTicks {
    let rate: Double
    /// The beat at which the picture that is waiting appears.
    private var shown: Int?

    init(rate: Double) { self.rate = rate }

    /// How long the picture before this one is to be seen, in milliseconds. Nil when this one takes its place at once.
    mutating func next(at time: Double) -> Int? {
        let beat = max(Int((time * rate - 0.01).rounded(.up)), 0)
        guard let shown else {
            // The first picture is there from the beginning.
            shown = 0
            return nil
        }
        guard beat > shown else { return nil }
        self.shown = beat
        return milliseconds(from: shown, to: beat)
    }

    /// The same for the last picture.
    func last(until end: Double) -> Int {
        let shown = shown ?? 0
        return max(milliseconds(from: shown, to: max(Int((end * rate).rounded()), shown + 1)), 1)
    }

    private func milliseconds(from first: Int, to second: Int) -> Int { Int((Double(second) * 1000 / rate).rounded()) - Int((Double(first) * 1000 / rate).rounded()) }
}

private extension MovieJob.Format {
    var animation: AnimationEncoder.Format {
        switch self {
        case .webp: .webp
        case .apng: .apng
        default: .gif
        }
    }
}
