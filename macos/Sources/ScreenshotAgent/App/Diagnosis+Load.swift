import AppKit
import Darwin
import ScreenshotKit

/// Records a window as large as the largest display, in which everything moves, and tells how much of the Mac that takes. The
/// window lies behind the desktop picture, so nobody sees it.
extension Diagnosis {
    private static let seconds = 40, pulse = 5

    func checkLoad() async {
        guard let screen = NSScreen.screens.max(by: { Self.pixels(of: $0) < Self.pixels(of: $1) }) else { return }
        let window = NSWindow(contentRect: screen.frame, styleMask: .borderless, backing: .buffered, defer: false)
        window.level = NSWindow.Level(rawValue: Int(CGWindowLevelForKey(.desktopWindow)) - 1)
        window.isReleasedWhenClosed = false
        window.contentView = MovingView(frame: CGRect(origin: .zero, size: screen.frame.size))
        window.orderFrontRegardless()
        let folder = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString, directoryHint: .isDirectory)
        defer {
            window.close()
            try? FileManager.default.removeItem(at: folder)
        }
        do {
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            let scale = screen.backingScaleFactor
            let job = RecordJob(
                source: .window(CGWindowID(window.windowNumber)), width: Int(screen.frame.width * scale), height: Int(screen.frame.height * scale),
                framesPerSecond: 60, codec: .hevc, capturesSystemSound: true, folder: try folder.bookmarkData())
            try await Task.sleep(for: .milliseconds(500))
            try await record(job)
        } catch {
            problem("Recording failed: \(error)")
        }
    }

    private func record(_ job: RecordJob) async throws {
        let client = RecorderClient()
        try await client.start(job)
        guard let process = client.process, var last = Load(of: process) else { return problem("Nobody knows which process records.") }
        print("Recording \(job.width) × \(job.height) pixels, 60 pictures per second, for \(Self.seconds) seconds.")
        for second in stride(from: Self.pulse, through: Self.seconds, by: Self.pulse) {
            try await Task.sleep(for: .seconds(Self.pulse))
            guard let now = Load(of: process) else { return problem("The recorder is gone.") }
            print(String(
                format: "  After %2d s: %.0f MB, %.0f %% of a core.", second, now.megabytes, (now.busy - last.busy) / (now.time - last.time) * 100))
            last = now
        }
        let result = try await client.stop().result
        print(String(format: "The movie has %.1f seconds and %lld MB. The recorder needed %.0f MB at most.", result.seconds, result.bytes >> 20, last.most))
    }

    private static func pixels(of screen: NSScreen) -> CGFloat {
        screen.frame.width * screen.frame.height * screen.backingScaleFactor * screen.backingScaleFactor
    }
}

/// What a process has needed so far.
private struct Load {
    var megabytes, most: Double
    /// Seconds.
    var busy, time: Double

    init?(of process: pid_t) {
        var usage = rusage_info_v4()
        let result = withUnsafeMutablePointer(to: &usage) { pointer in
            pointer.withMemoryRebound(to: rusage_info_t?.self, capacity: 1) { proc_pid_rusage(process, RUSAGE_INFO_V4, $0) }
        }
        var base = mach_timebase_info_data_t()
        guard result == 0, mach_timebase_info(&base) == KERN_SUCCESS else { return nil }
        let seconds = Double(base.numer) / Double(base.denom) / 1_000_000_000
        megabytes = Double(usage.ri_phys_footprint) / 1_048_576
        most = Double(usage.ri_lifetime_max_phys_footprint) / 1_048_576
        busy = Double(usage.ri_user_time + usage.ri_system_time) * seconds
        time = Double(mach_absolute_time()) * seconds
    }
}

/// Never the same for two pictures.
private final class MovingView: NSView {
    override init(frame: CGRect) {
        super.init(frame: frame)
        wantsLayer = true
        let ground = CAGradientLayer()
        ground.frame = bounds
        ground.colors = [NSColor.systemIndigo, .systemTeal, .systemPink].map(\.cgColor)
        ground.add(Self.motion("startPoint", from: CGPoint.zero, to: CGPoint(x: 1, y: 0.4), seconds: 7), forKey: nil)
        layer?.addSublayer(ground)
        for index in 0..<160 {
            let tile = CALayer(), column = CGFloat(index % 16), row = CGFloat(index / 16), side = bounds.width / 24
            tile.bounds = CGRect(x: 0, y: 0, width: side, height: side)
            tile.cornerRadius = side / 5
            tile.backgroundColor = NSColor(hue: column / 16, saturation: 0.7, brightness: 0.95, alpha: 1).cgColor
            let start = CGPoint(x: (column + 0.5) * bounds.width / 16, y: (row + 0.5) * bounds.height / 10)
            tile.position = start
            let end = CGPoint(x: start.x + side * sin(column), y: start.y + side * cos(row))
            tile.add(Self.motion("position", from: start, to: end, seconds: 1 + Double(index % 7) / 5), forKey: nil)
            layer?.addSublayer(tile)
        }
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    private static func motion(_ key: String, from: CGPoint, to: CGPoint, seconds: Double) -> CABasicAnimation {
        let motion = CABasicAnimation(keyPath: key)
        (motion.fromValue, motion.toValue, motion.duration) = (from, to, seconds)
        (motion.autoreverses, motion.repeatCount) = (true, .infinity)
        return motion
    }
}
