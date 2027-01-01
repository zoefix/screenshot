import AppKit
import EncoderKit
import Export
import ScreenshotKit
@testable import ScreenshotAgent

/// Takes hundreds of screenshots of a made-up screen and watches the memory (spec/ARCHITECTURE.md 7).
final class MemoryCheck {
    private let stage: Stage
    private let preferences: Preferences
    private let thumbnails: ThumbnailStack
    private let delivery: ImageDelivery
    private let captures: CaptureController
    private let folder: URL
    private let watchdog = Watchdog()

    init() {
        stage = Stage(size: CGSize(width: 2560, height: 1440))
        let suite = "io.github.zoefix.screenshot.probe"
        UserDefaults.standard.removePersistentDomain(forName: suite)
        preferences = Preferences(suite: suite)
        folder = FileManager.default.temporaryDirectory.appending(path: "screenshot-probe-\(getpid())", directoryHint: .isDirectory)
        preferences[Key.saveFolder] = folder.path
        preferences[Key.onboardingDone] = true
        preferences[Key.thumbnailSeconds] = 2
        thumbnails = ThumbnailStack(preferences: preferences, level: Stage.level)
        delivery = ImageDelivery(
            preferences: preferences, encoder: InProcessEncoder(), thumbnails: thumbnails,
            pasteboard: NSPasteboard(name: NSPasteboard.Name("screenshot-probe-\(getpid())")),
            recent: RecentFiles(root: folder.appending(path: "Recent", directoryHint: .isDirectory)))
        captures = CaptureController(source: stage.source, preferences: preferences, delivery: delivery, environment: stage.environment)
        thumbnails.delivery = delivery
    }

    /// Milliseconds between captures. With 0 they follow each other as fast as they can.
    private let pause = ProcessInfo.processInfo.environment["PROBE_PAUSE"].flatMap { Int($0) } ?? 400

    /// Returns false when a limit was exceeded.
    func run(rounds: Int) async -> Bool {
        defer { try? FileManager.default.removeItem(at: folder) }
        // The first captures load fonts, colors and frameworks that stay for good reason.
        for _ in 0..<5 { await capture() }
        await settle()
        let start = Footprint.megabytes
        print(String(format: "after warm-up: %.1f MB", start))
        var durations: [Double] = []
        for round in 1...rounds {
            durations.append(await capture(save: round.isMultiple(of: 10)))
            try? await Task.sleep(for: .milliseconds(pause))
            if round.isMultiple(of: max(1, rounds / 5)) { print(String(format: "%5d captures: %.1f MB", round, Footprint.megabytes)) }
        }
        await settle()
        let end = Footprint.megabytes, sorted = durations.sorted()
        print(String(format: "settled: %.1f MB, growth %.1f MB, peak %.0f MB", end, end - start, Footprint.peakMegabytes))
        print(String(format: "from decision to clipboard: median %.0f ms, p95 %.0f ms", sorted[sorted.count / 2], sorted[sorted.count * 95 / 100]))
        await hold()
        return check("growth", end - start, atMost: 5) && check("resident memory", end, atMost: 45)
    }

    /// What each part of a capture leaves behind.
    func explain() async {
        defer { try? FileManager.default.removeItem(at: folder) }
        func report(_ name: String) async {
            await settle()
            print(String(format: "%6.1f MB  %@", Footprint.megabytes, name))
        }
        await report("started")
        for round in 1...6 {
            await open()
            captures.currentSession!.cancel()
            if round == 1 || round == 6 { await report("selection opened \(round) times") }
        }
        for round in 1...6 {
            await open()
            stage.drag(captures.currentSession!, from: CGPoint(x: 260, y: 120), to: CGPoint(x: 1240, y: 760))
            try? await Task.sleep(for: .seconds(0.3))
            captures.currentSession!.cancel()
            if round == 1 || round == 6 { await report("tools shown \(round) times") }
        }
        preferences[Key.showThumbnail] = false
        for round in 1...20 {
            await capture()
            if round == 1 || round.isMultiple(of: 10) { await report("\(round) images copied") }
        }
        preferences[Key.showThumbnail] = true
        for round in 1...20 {
            await capture()
            if round == 1 || round.isMultiple(of: 10) { await report("\(round) thumbnails shown") }
        }
        for round in 1...20 {
            await showText()
            if round == 1 || round.isMultiple(of: 10) { await report("\(round) texts shown") }
        }
        for round in 1...20 {
            await pinText()
            if round == 1 || round.isMultiple(of: 10) { await report("\(round) texts selected in pinned images") }
        }
        await hold()
    }

    /// A page of text, as the reader service would find it.
    private static let page: ReadResult = {
        let lines = (0..<40).map { row in
            let words = (0..<8).map { TextWord(range: $0 * 6..<$0 * 6 + 5, area: CGRect(x: $0 * 120, y: row * 34, width: 100, height: 24)) }
            return TextLine(
                text: Array(repeating: "words", count: 8).joined(separator: " "), area: CGRect(x: 0, y: row * 34, width: 940, height: 24),
                confidence: 1, words: words)
        }
        let text = lines.map(\.text).joined(separator: "\n")
        return ReadResult(blocks: [TextBlock(lines: lines, text: text, area: CGRect(x: 0, y: 0, width: 940, height: 1360))], text: text, layout: text + " ")
    }()

    private func showText() async {
        let panel = TextPanel(beside: CGRect(x: 200, y: 200, width: 400, height: 300), seconds: 60)
        panel.level = Stage.level
        panel.show(.found(Self.page))
        panel.orderBack(nil)
        try? await Task.sleep(for: .seconds(0.2))
        panel.dismiss()
        try? await Task.sleep(for: .seconds(0.2))
    }

    private func pinText() async {
        let frames = try! await stage.source.capture([stage.display], options: CaptureOptions())
        let content = try! ContentLoader(source: stage.source, options: CaptureOptions()).content(of: CGRect(x: 250, y: 110, width: 900, height: 600), in: frames).cut()
        let panel = PinPanel(content)
        panel.level = Stage.level
        panel.beginReading()
        panel.orderBack(nil)
        try? await Task.sleep(for: .seconds(0.2))
        panel.show(PictureText(Self.page))
        try? await Task.sleep(for: .seconds(0.2))
        panel.disappear()
        try? await Task.sleep(for: .seconds(0.3))
    }

    /// Time to look at the process with `heap`, `vmmap` or `footprint`.
    private func hold() async {
        guard ProcessInfo.processInfo.environment["PROBE_HOLD"] != nil else { return }
        print("holding", getpid())
        try? await Task.sleep(for: .seconds(120))
    }

    private func open() async {
        watchdog.begin("the beginning of a selection")
        captures.start(.area)
        while captures.currentSession == nil { await Task.yield() }
    }

    @discardableResult
    private func capture(save: Bool = false) async -> Double {
        await open()
        let session = captures.currentSession!
        stage.drag(session, from: CGPoint(x: 260, y: 120), to: CGPoint(x: 1240, y: 760))
        watchdog.begin("the delivery of an image, with a selection that is \(captures.currentSession === session ? "open" : "gone")")
        let begin = ContinuousClock.now
        await withCheckedContinuation { continuation in
            delivery.onDelivered = { [weak self] _ in
                self?.delivery.onDelivered = nil
                continuation.resume()
            }
            stage.press(session, save ? 1 : KeyCode.returnKey, save ? "s" : "\r")
        }
        watchdog.rest()
        return (ContinuousClock.now - begin) / .milliseconds(1)
    }

    private func settle() async {
        thumbnails.closeAll()
        try? await Task.sleep(for: .seconds(4))
    }

    private func check(_ name: String, _ value: Double, atMost limit: Double) -> Bool {
        let isFine = value <= limit
        print(String(format: "%@ %@: %.1f MB (limit %.0f MB)", isFine ? "ok  " : "FAIL", name, value, limit))
        return isFine
    }
}

/// Stands in for the encoder service, which only exists inside the app bundle.
nonisolated struct InProcessEncoder: ImageEncoding {
    func encode(_ picture: Bitmap, light: BrightPicture?, job: EncodeJob) async throws -> Data {
        try ImageFileWriter.write(picture.surface, light: light?.surface, job: job)
    }
    func convert(_ image: Data, job: EncodeJob) async throws -> Data { try ImageFileWriter.convert(image, job: job) }
}

nonisolated enum Footprint {
    static var megabytes: Double { Double(info.phys_footprint) / 1_048_576 }
    static var peakMegabytes: Double { Double(info.ledger_phys_footprint_peak) / 1_048_576 }

    private static var info: task_vm_info_data_t {
        var info = task_vm_info_data_t()
        var count = mach_msg_type_number_t(MemoryLayout<task_vm_info_data_t>.size / MemoryLayout<integer_t>.size)
        withUnsafeMutablePointer(to: &info) { pointer in
            pointer.withMemoryRebound(to: integer_t.self, capacity: Int(count)) {
                _ = task_info(mach_task_self_, task_flavor_t(TASK_VM_INFO), $0, &count)
            }
        }
        return info
    }
}
