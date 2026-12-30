import CoreMedia
import CoreVideo
import Foundation
import MovieKit
import ScreenshotKit

/// A stretch of a replay that was written without a break. It begins with its first picture.
final class ReplayTake {
    /// On the clock of the samples. Nil until the first picture has come.
    private(set) var start: CMTime?
    private let folder: URL
    private let pictures: SegmentWriter
    private let sounds: [(sound: RecordResult.Sound, writer: SegmentWriter)]

    init(_ job: RecordJob, in root: URL) throws {
        let place = root.appending(path: UUID().uuidString, directoryHint: .isDirectory)
        let format = VideoFormat(width: job.width, height: job.height, framesPerSecond: job.framesPerSecond, codec: job.codec)
        folder = place
        pictures = try SegmentWriter(format, in: place.appending(path: "pictures", directoryHint: .isDirectory))
        sounds = try job.sounds.map { sound in
            (sound, try SegmentWriter(soundIn: place.appending(path: sound.rawValue, directoryHint: .isDirectory)))
        }
    }

    var hasFailed: Bool { pictures.hasFailed || sounds.contains { $0.writer.hasFailed } }

    /// Returns whether it is written. A picture for which the encoder has no time is left out.
    @discardableResult
    func show(_ picture: CVPixelBuffer, at time: CMTime) -> Bool {
        if start == nil { start = time }
        return place(of: time).map { pictures.append(picture, at: $0) } ?? false
    }

    func hear(_ sample: CMSampleBuffer, of sound: RecordResult.Sound) {
        guard let place = place(of: sample.presentationTimeStamp) else { return }
        sounds.first { $0.sound == sound }?.writer.append(sample, at: place)
    }

    /// `time` is so long ago that no sound can still be on its way.
    func fillSilence(until time: CMTime) {
        guard let place = place(of: time) else { return }
        for (_, writer) in sounds { writer.fillSilence(until: place) }
    }

    /// Whether everything that happened until then is on the disk.
    func isComplete(until time: CMTime) -> Bool {
        guard let place = place(of: time), let shown = pictures.shelf.end, shown >= place else { return false }
        // Nobody waits for a sound that has never come.
        return sounds.allSatisfy { sound in sound.writer.shelf.end.map { $0 >= place } ?? true }
    }

    func forget(before time: CMTime) {
        guard let place = place(of: time) else { return }
        for writer in writers { writer.shelf.forget(before: place) }
    }

    /// What there is of a stretch of time. Nil if there are no pictures.
    func excerpt(from first: CMTime, to last: CMTime, in root: URL) throws -> ReplayExcerpt? {
        guard let from = place(of: first), let to = place(of: last), let beginning = pictures.shelf.beginning else { return nil }
        let shown = pictures.shelf.segments.filter { $0.range.end > from && $0.range.start < to }
        guard let earliest = shown.first?.range else { return nil }
        // A movie can only begin with a segment, or something from before would still be in the file. If nothing has changed for
        // a while, a segment is longer and consists of a single picture.
        let isStill = earliest.duration > CMTime(value: 2, timescale: 1)
        let range = CMTimeRange(start: isStill ? max(earliest.start, from) : earliest.start, end: to)
        var tracks = [ReplayExcerpt.Track(sound: nil, beginning: beginning, segments: shown)]
        for (sound, writer) in sounds {
            let heard = writer.shelf.segments.filter { $0.range.end > range.start && $0.range.start < to }
            guard let beginning = writer.shelf.beginning, !heard.isEmpty else { continue }
            tracks.append(ReplayExcerpt.Track(sound: sound, beginning: beginning, segments: heard))
        }
        return try ReplayExcerpt(range: range, tracks: tracks, in: root)
    }

    func close() {
        for writer in writers { writer.cancel() }
        try? FileManager.default.removeItem(at: folder)
    }

    private var writers: [SegmentWriter] { [pictures] + sounds.map { $0.writer } }

    /// A moment on the clock of the writers.
    private func place(of time: CMTime) -> CMTime? { start.map { time - $0 + SegmentWriter.beginning } }
}
