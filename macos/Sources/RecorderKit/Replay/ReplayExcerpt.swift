import AVFoundation
import Foundation
import ScreenshotKit

/// The part of a replay that becomes a movie. It has links of its own to the segments, so the replay may go on deleting them.
struct ReplayExcerpt: Sendable {
    struct Track: Sendable {
        /// Nil for the pictures.
        var sound: RecordResult.Sound?
        var beginning: URL
        var segments: [SegmentShelf.Segment]
    }

    /// On the clock of the segments.
    let range: CMTimeRange
    private let tracks: [Track]
    private let folder: URL

    init(range: CMTimeRange, tracks: [Track], in root: URL) throws {
        let place = root.appending(path: UUID().uuidString, directoryHint: .isDirectory), manager = FileManager.default
        var linked: [Track] = []
        do {
            try manager.createDirectory(at: place, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
            for (index, track) in tracks.enumerated() {
                func link(_ file: URL) throws -> URL {
                    let link = place.appending(path: "\(index)-\(file.lastPathComponent)")
                    try manager.linkItem(at: file, to: link)
                    return link
                }
                let segments = try track.segments.map { SegmentShelf.Segment(file: try link($0.file), range: $0.range) }
                linked.append(Track(sound: track.sound, beginning: try link(track.beginning), segments: segments))
            }
        } catch {
            try? manager.removeItem(at: place)
            throw error
        }
        self.range = range
        self.tracks = linked
        folder = place
    }

    func remove() { try? FileManager.default.removeItem(at: folder) }

    /// Puts the tracks into one movie, without encoding anything again. Returns the sounds that are in it.
    func write(to file: URL) async throws -> [RecordResult.Sound] {
        let composition = AVMutableComposition()
        var sounds: [RecordResult.Sound] = [], hasPictures = false
        for (index, track) in tracks.enumerated() {
            let asset = AVURLAsset(url: try joined(track, as: "\(index).mp4"), options: [AVURLAssetPreferPreciseDurationAndTimingKey: true])
            let kind: AVMediaType = track.sound == nil ? .video : .audio
            guard let source = try await asset.loadTracks(withMediaType: kind).first, let last = track.segments.last?.range.end else { continue }
            let available = try await source.load(.timeRange)
            // Such a file may count from its first segment instead of the beginning of the replay. Its end tells.
            let difference = available.end - last, shift = abs(difference.seconds) < 1 ? .zero : difference
            let wanted = CMTimeRange(start: range.start + shift, end: range.end + shift).intersection(available)
            guard !wanted.isEmpty,
                  let target = composition.addMutableTrack(withMediaType: kind, preferredTrackID: kCMPersistentTrackID_Invalid) else { continue }
            try target.insertTimeRange(wanted, of: source, at: wanted.start - shift - range.start)
            if let sound = track.sound { sounds.append(sound) } else { hasPictures = true }
        }
        guard hasPictures, let export = AVAssetExportSession(asset: composition, presetName: AVAssetExportPresetPassthrough) else {
            throw RecordError.empty
        }
        export.shouldOptimizeForNetworkUse = true
        // Unlike a writer, an export does not take the place of a file that is there.
        try? FileManager.default.removeItem(at: file)
        try await export.export(to: file, as: .mp4)
        return sounds
    }

    /// One segment after the other behind what says what they are made of: that is a movie again.
    private func joined(_ track: Track, as name: String) throws -> URL {
        let file = folder.appending(path: name)
        guard FileManager.default.createFile(atPath: file.path, contents: nil, attributes: [.posixPermissions: 0o600]) else {
            throw CocoaError(.fileWriteUnknown)
        }
        let handle = try FileHandle(forWritingTo: file)
        defer { try? handle.close() }
        for part in [track.beginning] + track.segments.map(\.file) {
            // Never all of them at once: a minute may well have hundreds of megabytes.
            try autoreleasepool { try handle.write(contentsOf: Data(contentsOf: part)) }
        }
        return file
    }
}
