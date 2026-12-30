import AVFoundation
import Foundation
import Synchronization

/// The segments of one track on the disk. The writer adds them from a thread of its own, everybody else comes from the queue
/// of the replay.
final class SegmentShelf: NSObject, AVAssetWriterDelegate, Sendable {
    struct Segment: Sendable, Equatable {
        var file: URL
        /// On the clock of the writer.
        var range: CMTimeRange
    }

    private struct Contents: Sendable {
        /// Says what all segments are made of.
        var beginning: URL?
        var segments: [Segment] = []
        var count = 0
        var hasFailed = false
    }

    private let folder: URL
    private let contents = Mutex(Contents())

    /// The folder is for this track alone.
    init(folder: URL) throws {
        self.folder = folder
        super.init()
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
    }

    var beginning: URL? { contents.withLock { $0.beginning } }
    var segments: [Segment] { contents.withLock { $0.segments } }
    /// Of the last segment. Nil while there is none.
    var end: CMTime? { contents.withLock { $0.segments.last?.range.end } }
    /// Something could not be written.
    var hasFailed: Bool { contents.withLock { $0.hasFailed } }

    /// Deletes what ends before this time.
    func forget(before time: CMTime) {
        let old = contents.withLock { contents -> [Segment] in
            let old = Array(contents.segments.prefix { $0.range.end < time })
            contents.segments.removeFirst(old.count)
            return old
        }
        for segment in old { try? FileManager.default.removeItem(at: segment.file) }
    }

    /// Nothing stays in memory: every segment goes to the disk before the writer gets on.
    func assetWriter(
        _ writer: AVAssetWriter, didOutputSegmentData data: Data, segmentType: AVAssetSegmentType, segmentReport: AVAssetSegmentReport?
    ) {
        // The thread belongs to the system and may live for days without ever cleaning up.
        autoreleasepool {
            let isBeginning = segmentType == .initialization
            let number = contents.withLock { contents -> Int in
                if !isBeginning { contents.count += 1 }
                return contents.count
            }
            let file = folder.appending(path: isBeginning ? "beginning" : String(number))
            let isWritten = (try? data.write(to: file)) != nil
            contents.withLock { contents in
                if !isWritten {
                    contents.hasFailed = true
                } else if isBeginning {
                    contents.beginning = file
                } else {
                    contents.segments.append(Segment(file: file, range: Self.range(of: segmentReport, after: contents.segments.last?.range.end)))
                }
            }
        }
    }

    /// The system need not say when a segment begins and ends. They are a second long and follow each other.
    private static func range(of report: AVAssetSegmentReport?, after end: CMTime?) -> CMTimeRange {
        if let track = report?.trackReports.first, track.earliestPresentationTimeStamp.isNumeric, track.duration.isNumeric {
            return CMTimeRange(start: track.earliestPresentationTimeStamp, duration: track.duration)
        }
        return CMTimeRange(start: end ?? SegmentWriter.beginning, duration: SegmentWriter.interval)
    }
}
