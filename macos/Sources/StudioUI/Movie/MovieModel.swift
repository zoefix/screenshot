import AppKit
import AVFoundation
import Export
import MovieKit
import Observation
import ScreenshotKit

/// A recording in its window: what is played, what is kept of it, and what becomes of it.
@Observable
final class MovieModel {
    enum Phase: Equatable { case loading, ready, failed }

    static let pictures = 14
    /// Nothing shorter can be cut out, in seconds.
    static let shortest = 0.2

    let file: URL
    private(set) var phase = Phase.loading
    private(set) var summary: MovieSummary?
    /// Small pictures from the beginning to the end.
    private(set) var strip: [CGImage] = []
    /// The place of the playhead, in seconds.
    private(set) var time = 0.0
    private(set) var isPlaying = false
    private(set) var estimate: Int64?
    /// From 0 to 1 while something is being written.
    private(set) var progress: Double?
    /// Everything that is not about the part to keep. `start` and `end` stay empty in it.
    var job = MovieJob() { didSet { if job != oldValue { jobChanged(from: oldValue) } } }
    /// What is around the picture. The rest of the look comes from the settings.
    var style = OutputStyle.plain { didSet { if style != oldValue { followSettings() } } }
    /// How wide the result is, compared with what it could be.
    var share = 1.0 { didSet { if share != oldValue { fit() } } }
    /// While the user chooses a part of the picture.
    private(set) var crop: CropModel?
    private(set) var start = 0.0
    private(set) var end = 0.0

    @ObservationIgnored let player = AVPlayer()
    @ObservationIgnored private let preferences: Preferences
    @ObservationIgnored private var observer: Any?
    @ObservationIgnored private var estimating: Task<Void, Never>?
    @ObservationIgnored private var working: Task<URL, any Error>?

    init(_ file: URL, preferences: Preferences) {
        self.file = file
        self.preferences = preferences
    }

    var seconds: Double { summary?.seconds ?? 0 }
    var length: Double { (end - start) / job.speed }
    var isWhole: Bool { start == 0 && end == seconds }
    /// Whether the file as it is already is what is asked for.
    var isUnchanged: Bool { isWhole && job == MovieJob() }

    // MARK: Loading

    func load() async {
        guard phase == .loading else { return }
        do {
            let summary = try await MovieSummary(of: file)
            self.summary = summary
            end = summary.seconds
            let item = AVPlayerItem(url: file)
            item.audioTimePitchAlgorithm = .spectral
            player.replaceCurrentItem(with: item)
            player.actionAtItemEnd = .pause
            observer = player.addPeriodicTimeObserver(forInterval: CMTime(value: 1, timescale: 30), queue: .main) { [weak self] time in
                MainActor.assumeIsolated { self?.played(to: time.seconds) }
            }
            estimate = summary.bytes
            phase = .ready
            await loadStrip(summary)
        } catch {
            Log.studio.error("Movie was not opened: \(String(describing: error), privacy: .public)")
            phase = .failed
        }
    }

    private func loadStrip(_ summary: MovieSummary) async {
        let generator = AVAssetImageGenerator(asset: AVURLAsset(url: file))
        generator.maximumSize = CGSize(width: 240, height: 160)
        generator.requestedTimeToleranceBefore = .positiveInfinity
        generator.requestedTimeToleranceAfter = .positiveInfinity
        let times = (0..<Self.pictures).map { CMTime(seconds: summary.seconds * (Double($0) + 0.5) / Double(Self.pictures), preferredTimescale: 600) }
        for await result in generator.images(for: times) {
            if let image = try? result.image { strip.append(image) }
        }
    }

    /// Before the window goes away: the player keeps running otherwise.
    func close() {
        player.pause()
        if let observer { player.removeTimeObserver(observer) }
        observer = nil
        player.replaceCurrentItem(with: nil)
        estimating?.cancel()
        working?.cancel()
    }

    // MARK: Playing

    func togglePlaying() {
        if isPlaying { return pause() }
        if time < start || time >= end - 0.05 { seek(to: start) }
        player.currentItem?.forwardPlaybackEndTime = CMTime(seconds: end, preferredTimescale: 600)
        player.defaultRate = Float(job.speed)
        player.play()
        isPlaying = true
    }

    func pause() {
        player.pause()
        isPlaying = false
    }

    func seek(to second: Double) {
        time = min(max(second, 0), seconds)
        player.seek(to: CMTime(seconds: time, preferredTimescale: 600), toleranceBefore: .zero, toleranceAfter: .zero)
    }

    /// One picture back or forth.
    func step(by count: Int) {
        pause()
        seek(to: time + Double(count) / max(summary?.framesPerSecond ?? 30, 1))
    }

    private func played(to second: Double) {
        guard isPlaying else { return }
        time = min(second, seconds)
        if second >= end - 0.02 || player.timeControlStatus == .paused { pause() }
    }

    // MARK: Cutting

    func setStart(_ second: Double) {
        start = min(max(second, 0), end - Self.shortest)
        cut(at: start)
    }

    func setEnd(_ second: Double) {
        end = min(max(second, start + Self.shortest), seconds)
        cut(at: end)
    }

    func keepEverything() {
        (start, end) = (0, seconds)
        estimateLater()
    }

    private func cut(at second: Double) {
        pause()
        seek(to: second)
        estimateLater()
    }

    // MARK: The picture

    /// The whole picture in pixels.
    var bounds: CGRect { CGRect(x: 0, y: 0, width: summary?.width ?? 16, height: summary?.height ?? 9) }
    /// What is left of it.
    var area: CGRect { job.crop ?? bounds }
    /// The result in pixels, as long as nobody wants it smaller.
    var fullSize: (width: Int, height: Int) {
        MovieExporter.size(of: (Int(area.width), Int(area.height)), job.look, scale: job.scale)
    }

    /// Takes over what the settings say about corners, shadows and backdrops.
    func followSettings() {
        var new = job
        new.look = style == .plain ? nil : OutputLook(preferences: preferences, style: style)
        // Recordings do not tell how sharp the display was. Most of them are from this one.
        new.scale = new.look == nil ? MovieJob().scale : preferences[Key.recordScale] == .native ? NSScreen.main?.backingScaleFactor ?? 2 : 1
        job = new
        fit()
    }

    func beginCropping() {
        guard phase == .ready, crop == nil else { return }
        pause()
        crop = CropModel(area: area, bounds: bounds, scale: 1)
    }

    func endCropping(applying: Bool) {
        guard let crop else { return }
        if applying { job.crop = crop.area == bounds ? nil : crop.area }
        self.crop = nil
        fit()
    }

    /// Keeps the share when the size of the whole has changed.
    private func fit() { job.width = share == 1 ? nil : Int((Double(fullSize.width) * share).rounded()) }

    /// What lies behind the movie, if that is a picture.
    private func wallpaper() async -> Bitmap? {
        guard let backdrop = job.look?.backdrop, let sRGB = CGColorSpace(name: CGColorSpace.sRGB) else { return nil }
        let display = NSScreen.main?.displayID ?? CGMainDisplayID()
        return await Wallpaper.picture(for: backdrop, on: display, covering: fullSize, colorSpace: sRGB)
    }

    // MARK: The result

    private func jobChanged(from old: MovieJob) {
        if job.volumes != old.volumes { applyVolumes() }
        if job.speed != old.speed, isPlaying { player.rate = Float(job.speed) }
        estimateLater()
    }

    private func applyVolumes() {
        guard let item = player.currentItem else { return }
        Task {
            guard let tracks = try? await item.asset.loadTracks(withMediaType: .audio) else { return }
            let mix = AVMutableAudioMix()
            mix.inputParameters = zip(tracks, job.volumes).map { track, volume in
                let parameters = AVMutableAudioMixInputParameters(track: track)
                parameters.setVolume(Float(volume), at: .zero)
                return parameters
            }
            item.audioMix = mix
        }
    }

    private var finalJob: MovieJob {
        var job = job
        job.start = start > 0 ? start : nil
        job.end = end < seconds ? end : nil
        return job
    }

    private func estimateLater() {
        estimating?.cancel()
        guard phase == .ready else { return }
        guard !isUnchanged else { return estimate = summary?.bytes }
        estimate = nil
        estimating = Task { [file, finalJob] in
            guard (try? await Task.sleep(for: .milliseconds(450))) != nil else { return }
            let size = try? await MovieExporter.estimate(file, finalJob, wallpaper: await wallpaper())
            if !Task.isCancelled { estimate = size }
        }
    }

    /// Writes the result into a folder of its own, or takes the file as it is when there is nothing to change.
    private func finish() async throws -> URL {
        guard !isUnchanged else { return file }
        pause()
        estimating?.cancel()
        let folder = try FileManager.default.url(for: .itemReplacementDirectory, in: .userDomainMask, appropriateFor: file, create: true)
        let result = folder.appending(path: file.deletingPathExtension().lastPathComponent).appendingPathExtension(job.format.fileExtension)
        progress = 0
        defer { progress = nil }
        let wallpaper = await wallpaper()
        let work = Task { [file, finalJob] in
            try await MovieExporter.export(file, finalJob, wallpaper: wallpaper, to: result) { part in Task { @MainActor in self.report(part) } }
            return result
        }
        working = work
        do {
            return try await work.value
        } catch {
            try? FileManager.default.removeItem(at: folder)
            throw error
        }
    }

    /// What comes after the end is about something that is over.
    private func report(_ part: Double) { if progress != nil { progress = part } }

    func cancel() { working?.cancel() }

    /// A new file in the user's folder.
    func save() async throws -> URL {
        let result = try await finish(), saver = FileSaver(preferences)
        guard result != file else { return file }
        defer { try? FileManager.default.removeItem(at: result.deletingLastPathComponent()) }
        return try saver.take(result, context: FileSaver.Context(date: Date(), appName: nil, width: fullSize.width, height: fullSize.height, kind: .recording))
    }

    /// Puts the result where the original was, which goes to the Trash.
    func replace() async throws -> URL {
        let result = try await finish()
        guard result != file else { return file }
        defer { try? FileManager.default.removeItem(at: result.deletingLastPathComponent()) }
        let target = file.deletingPathExtension().appendingPathExtension(result.pathExtension)
        try FileManager.default.trashItem(at: file, resultingItemURL: nil)
        try FileManager.default.moveItem(at: result, to: target)
        return target
    }

    /// A file to hand to other apps. The system clears its folder.
    func share() async throws -> URL { try await finish() }
}
