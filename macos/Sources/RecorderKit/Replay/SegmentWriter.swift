import AVFoundation
import MovieKit
import ScreenshotKit
import UniformTypeIdentifiers

/// Writes one track of a replay as segments of a second. Every track has a writer of its own: the system allows a single
/// sound next to the pictures, and this way none of them ever waits for another. Only one thread may use it at a time.
final class SegmentWriter {
    static let interval = CMTime(value: 1, timescale: 1)
    /// Compressed sound begins a little before its first sample, and there is no time before zero.
    static let beginning = CMTime(value: 10, timescale: 1)

    let shelf: SegmentShelf
    private let writer: AVAssetWriter
    private let input: AVAssetWriterInput
    private let pictures: AVAssetWriterInputPixelBufferAdaptor?
    private var last = CMTime.negativeInfinity

    /// Writes pictures.
    convenience init(_ format: VideoFormat, in folder: URL) throws {
        let input = AVAssetWriterInput(mediaType: .video, outputSettings: format.settings)
        try self.init(input, AVAssetWriterInputPixelBufferAdaptor(assetWriterInput: input, sourcePixelBufferAttributes: nil), in: folder)
    }

    /// Writes a sound.
    convenience init(soundIn folder: URL) throws {
        try self.init(AVAssetWriterInput(mediaType: .audio, outputSettings: VideoFormat.sound), nil, in: folder)
    }

    private init(_ input: AVAssetWriterInput, _ pictures: AVAssetWriterInputPixelBufferAdaptor?, in folder: URL) throws {
        shelf = try SegmentShelf(folder: folder)
        self.input = input
        self.pictures = pictures
        input.expectsMediaDataInRealTime = true
        writer = AVAssetWriter(contentType: .mpeg4Movie)
        writer.outputFileTypeProfile = .mpeg4AppleHLS
        writer.preferredOutputSegmentInterval = Self.interval
        writer.initialSegmentStartTime = Self.beginning
        writer.delegate = shelf
        writer.add(input)
        guard writer.startWriting() else { throw writer.error ?? CocoaError(.fileWriteUnknown) }
        writer.startSession(atSourceTime: Self.beginning)
    }

    var hasFailed: Bool { writer.status == .failed || shelf.hasFailed }

    /// Two pictures never have the same time, and the later one always counts. Returns whether it is written.
    @discardableResult
    func append(_ picture: CVPixelBuffer, at time: CMTime) -> Bool {
        let place = time > last ? time : last + CMTime(value: 1, timescale: 1000)
        guard writer.status == .writing, input.isReadyForMoreMediaData, pictures?.append(picture, withPresentationTime: place) == true
        else { return false }
        last = place
        return true
    }

    func append(_ sample: CMSampleBuffer, at time: CMTime) {
        guard time >= Self.beginning, time > last, writer.status == .writing, input.isReadyForMoreMediaData,
              let moved = sample.moved(to: time), input.append(moved) else { return }
        last = time
    }

    /// Lets go of everything that is not on the disk yet.
    func cancel() { if writer.status == .writing { writer.cancelWriting() } }
}
