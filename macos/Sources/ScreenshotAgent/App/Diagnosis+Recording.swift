import AppKit
import ImageIO
import ScreenshotKit

/// Records a small window of its own that changes its color, and turns the movie into an animation. Then it keeps the last
/// seconds of the same window as a replay does.
extension Diagnosis {
    private static let colors: [NSColor] = [.init(srgbRed: 1, green: 0, blue: 0, alpha: 1), .init(srgbRed: 0, green: 0.75, blue: 0.25, alpha: 1), .init(srgbRed: 0.1, green: 0.3, blue: 1, alpha: 1)]

    /// How many seconds each of them stays. A busy virtual machine may need one for a single picture.
    private static let pause = Machine.isVirtual ? 1.8 : 0.6

    func checkRecording() async {
        guard let screen = NSScreen.main else { return }
        let size = CGSize(width: 240, height: 160), display = screen.display
        let place = CGRect(x: screen.visibleFrame.minX + 20, y: screen.visibleFrame.maxY - size.height - 20, width: size.width, height: size.height)
        let window = NSWindow(contentRect: place, styleMask: .borderless, backing: .buffered, defer: false)
        window.level = .screenSaver
        window.ignoresMouseEvents = true
        window.isReleasedWhenClosed = false
        window.backgroundColor = Self.colors[0]
        window.orderFrontRegardless()
        let folder = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString, directoryHint: .isDirectory)
        defer {
            window.close()
            try? FileManager.default.removeItem(at: folder)
        }
        do {
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            let area = Desktop.flipped(place).offsetBy(dx: -display.frame.minX, dy: -display.frame.minY)
            // Everything of this app is hidden, as in a real recording, and the window becomes an exception later.
            let job = RecordJob(
                source: .display(display.id), area: area, width: Int(size.width * display.scale), height: Int(size.height * display.scale),
                framesPerSecond: 30, capturesSystemSound: true, hiddenProcesses: [getpid()], folder: try folder.bookmarkData())
            try await Task.sleep(for: .milliseconds(300))
            try await record(job, of: window, in: folder)
            try await recordAlone(window, like: job, in: folder)
            try await replay(job, of: window, in: folder)
        } catch {
            problem("Recording failed: \(error)")
        }
    }

    /// One color after the other. Each of them changes a little all the time: a busy virtual machine may lose a picture, and the system only takes
    /// the next one when there is something new.
    private func play(_ window: NSWindow) async throws {
        for color in Self.colors {
            let other = color.blended(withFraction: 0.02, of: .white) ?? color, end = ContinuousClock.now + .seconds(Self.pause)
            var isOther = false
            while ContinuousClock.now < end {
                window.backgroundColor = isOther ? other : color
                isOther.toggle()
                try await Task.sleep(for: .milliseconds(150))
            }
        }
    }

    private func record(_ job: RecordJob, of window: NSWindow, in folder: URL) async throws {
        var job = job
        let cold = RecorderClient(), start = ContinuousClock.now
        try await cold.start(job)
        let unprepared = Self.milliseconds(since: start)
        await cold.discard()

        let client = RecorderClient(), beginning = ContinuousClock.now
        var preparation: Double?
        // It says how loud it is as soon as it is ready.
        client.onProgress = { _ in if preparation == nil { preparation = Self.milliseconds(since: beginning) } }
        client.prepare(job)
        job.shownWindows = [CGWindowID(window.windowNumber)]
        client.show(windows: job.shownWindows)
        // As long as somebody looks at the bar.
        try await Task.sleep(for: .seconds(2))
        let asked = ContinuousClock.now
        try await client.start(job)
        let delay = Self.milliseconds(since: asked)
        try await play(window)
        let result = try await client.stop().result, shortest = 3 * Self.pause - 0.1
        guard (shortest...shortest + (Machine.isVirtual ? 4 : 0.9)).contains(result.seconds), result.sounds == [.system] else {
            return problem("The recording has \(result.seconds) seconds and \(result.sounds.count) sounds.")
        }
        try await MovieConverter().convert(result.file, in: job.folder, MovieJob(format: .gif, framesPerSecond: 15), to: "copy.gif")
        try await MovieConverter().convert(result.file, in: job.folder, MovieJob(start: 0.5, speed: 2), to: "copy.mp4")
        let (pictures, colors) = try Self.look(at: folder.appending(path: "copy.gif"))
        let bytes = try ["copy.gif", "copy.mp4"].map { try folder.appending(path: $0).resourceValues(forKeys: [.fileSizeKey]).fileSize ?? 0 }
        guard colors == [0, 1, 2] else { return problem("The recording shows the colors \(colors), in \(pictures) pictures.") }
        print(String(
            format: "Recording: ready after %.0f ms, then its first picture %.0f ms after the start (%.0f ms unprepared).",
            preparation ?? -1, delay, unprepared))
        print(String(
            format: "Recording: %.1f seconds, %d × %d pixels, %lld KB. As GIF %d KB with %d pictures, cut and faster %d KB.",
            result.seconds, result.width, result.height, result.bytes / 1024, bytes[0] / 1024, pictures, bytes[1] / 1024))
    }

    /// The window on its own, which goes another way through the system than a part of a display.
    private func recordAlone(_ window: NSWindow, like job: RecordJob, in folder: URL) async throws {
        let folder = folder.appending(path: "window", directoryHint: .isDirectory)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        window.backgroundColor = Self.colors[0]
        let client = RecorderClient(), place = try folder.bookmarkData()
        try await client.start(RecordJob(
            source: .window(CGWindowID(window.windowNumber)), width: job.width, height: job.height, framesPerSecond: 30, folder: place))
        try await play(window)
        let result = try await client.stop().result
        try await MovieConverter().convert(result.file, in: place, MovieJob(format: .gif, framesPerSecond: 15), to: "copy.gif")
        let colors = try Self.look(at: folder.appending(path: "copy.gif")).colors
        guard colors == [0, 1, 2] else { return problem("The recording of a window shows the colors \(colors).") }
        print(String(format: "Recording a window: right, %.1f seconds.", result.seconds))
    }

    /// Goes through the colors for longer than it keeps them, so the first one must be gone.
    private func replay(_ job: RecordJob, of window: NSWindow, in folder: URL) async throws {
        var job = job
        job.shownWindows = [CGWindowID(window.windowNumber)]
        let client = ReplayClient()
        defer { client.close() }
        try await client.start(ReplayJob(recording: job, seconds: 3))
        for (color, seconds) in zip(Self.colors, [1.0, 2, 2]) {
            window.backgroundColor = color
            try await Task.sleep(for: .seconds(seconds))
        }
        for name in ["first", "second"] {
            let start = ContinuousClock.now, result = try await client.save(in: job.folder).result, delay = Self.milliseconds(since: start)
            try await MovieConverter().convert(result.file, in: job.folder, MovieJob(format: .gif, framesPerSecond: 15), to: name + ".gif")
            let colors = try Self.look(at: folder.appending(path: name + ".gif")).colors
            guard (2.5...5.5).contains(result.seconds), colors.last == 2, !colors.contains(0), result.sounds == [.system] else {
                return problem("The \(name) replay has \(result.seconds) seconds and the colors \(colors).")
            }
            print(String(format: "Replay: %@ one saved after %.0f ms, %.1f seconds, %lld KB.", name, delay, result.seconds, result.bytes / 1024))
        }
    }

    private static func milliseconds(since start: ContinuousClock.Instant) -> Double { (ContinuousClock.now - start) / .milliseconds(1) }

    /// How many pictures an animation has, and which of the colors it goes through.
    private static func look(at file: URL) throws -> (pictures: Int, colors: [Int]) {
        guard let source = CGImageSourceCreateWithURL(file as CFURL, nil) else { return (0, []) }
        let count = CGImageSourceGetCount(source)
        var seen: [Int] = []
        for index in 0..<count {
            guard let image = CGImageSourceCreateImageAtIndex(source, index, nil), let sRGB = CGColorSpace(name: CGColorSpace.sRGB) else { continue }
            var pixel = [UInt8](repeating: 0, count: 4)
            let context = CGContext(
                data: &pixel, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4, space: sRGB, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
            context?.draw(image, in: CGRect(x: -image.width / 2, y: -image.height / 2, width: image.width, height: image.height))
            let distances = colors.map { color in
                zip([color.redComponent, color.greenComponent, color.blueComponent], pixel).map { abs($0 * 255 - CGFloat($1)) }.max() ?? 255
            }
            if let best = distances.indices.min(by: { distances[$0] < distances[$1] }), distances[best] < 40, seen.last != best { seen.append(best) }
        }
        return (count, seen)
    }
}
