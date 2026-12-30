import AppKit
import Export
import ScreenshotCore
import ScreenshotKit
import SwiftUI
@testable import ScreenshotAgent
@testable import StudioUI

/// Opens the history with thousands of captures and scrolls through all of them, watching time and memory.
final class HistoryCheck {
    private let stage = Stage()
    private let preferences: Preferences
    private let store = CaptureStore(
        root: FileManager.default.temporaryDirectory.appending(path: "screenshot-probe-history-\(getpid())", directoryHint: .isDirectory))

    init() {
        let suite = "io.github.zoefix.screenshot.probe"
        UserDefaults.standard.removePersistentDomain(forName: suite)
        preferences = Preferences(suite: suite)
    }

    /// Returns false when a limit was exceeded.
    func run(count: Int) async throws -> Bool {
        defer { try? FileManager.default.removeItem(at: store.root) }
        try await fill(count)
        let clock = ContinuousClock(), before = Footprint.megabytes
        print(String(format: "%d captures on disk, %.1f MB in memory", count, before))

        let studio = Studio(preferences: preferences, service: UpdaterClient(), captures: store) { _ in }, model = HistoryModel(studio)
        let content = HistoryView(model: model).environment(studio).environment(\.locale, Locale(identifier: Localization.current))
        let window = HistoryWindow(model, content)
        window.setFrameAutosaveName("")
        window.level = Stage.level
        var start = clock.now
        window.orderBack(nil)
        while model.days == nil { try await Task.sleep(for: .milliseconds(2)) }
        guard let scrollView = await find(HistoryScrollView.self, in: window), let grid = scrollView.documentView else { return false }
        window.displayIfNeeded()
        let opened = milliseconds(clock.now - start)
        try await Task.sleep(for: .seconds(1))
        print(String(format: "opened in %.0f ms, %.1f MB, %.0f points high", opened, Footprint.megabytes, grid.frame.height))

        // As fast as somebody who throws the scroller, with 60 steps in a second.
        var steps: [Double] = []
        let visible = scrollView.contentView.bounds.height, end = max(0, grid.frame.height - visible), stride = max(end / 600, 40)
        var y: CGFloat = 0
        while y < end {
            y = min(end, y + stride)
            start = clock.now
            scrollView.contentView.scroll(to: CGPoint(x: 0, y: y))
            scrollView.reflectScrolledClipView(scrollView.contentView)
            window.layoutIfNeeded()
            window.displayIfNeeded()
            CATransaction.flush()
            steps.append(milliseconds(clock.now - start))
            try await Task.sleep(for: .milliseconds(max(1, 16 - Int(steps[steps.count - 1]))))
        }
        steps.sort()
        print(String(
            format: "%d steps of %.0f points: median %.1f ms, p95 %.1f ms, slowest %.1f ms", steps.count, stride, steps[steps.count / 2],
            steps[steps.count * 95 / 100], steps[steps.count - 1]))
        try await Task.sleep(for: .seconds(1))
        let scrolled = Footprint.megabytes
        print(String(format: "after scrolling: %.1f MB, peak %.0f MB", scrolled, Footprint.peakMegabytes))

        start = clock.now
        model.filter.query = "aurora"
        let shown = model.shown.count
        while model.shown.count == shown { try await Task.sleep(for: .milliseconds(1)) }
        print(String(format: "searched in %.0f ms, %d found", milliseconds(clock.now - start), model.shown.count))
        try await Task.sleep(for: .seconds(1))

        window.contentViewController = nil
        window.close()
        return check("opening", opened, atMost: 700, "ms") && check("p95 of a step", steps[steps.count * 95 / 100], atMost: 16, "ms")
            && check("memory", scrolled - before, atMost: 120, "MB")
    }

    /// The pictures of a few captures under many names, spread over the last months.
    private func fill(_ count: Int) async throws {
        let frame = try await stage.source.capture([stage.display], options: CaptureOptions())
        let loader = ContentLoader(source: stage.source, options: CaptureOptions())
        let areas = [StageScene.selection, StageScene.card, StageSource.window, StageScene.button.insetBy(dx: -60, dy: -40), stage.display.frame]
        var previews: [(Data, ImageContent)] = []
        for area in areas {
            let content = try loader.content(of: area, in: frame).cut()
            let exporter = ImageExporter(settings: ExportSettings(preferences, style: .transparent), encoder: InProcessEncoder())
            previews.append((try await exporter.preview(of: content), content))
        }
        let apps = ["Aurora", "Safari", "Notes", "Mail", "Figma"]
        for index in 0..<count {
            let (preview, content) = previews[index % previews.count]
            let entry = CaptureEntry(
                date: Date(timeIntervalSinceNow: -Double(index) * 1_700), kind: .selection, appName: apps[index % apps.count],
                width: content.region.width, height: content.region.height, scale: content.scale, isShaped: false, style: .transparent, hasMarks: false)
            // Nobody looks at the image itself here.
            try store.add(entry, image: preview, marks: nil, preview: preview)
        }
    }

    private func find<View: NSView>(_ type: View.Type, in window: NSWindow) async -> View? {
        func search(_ view: NSView) -> View? { view as? View ?? view.subviews.lazy.compactMap(search).first }
        for _ in 0..<200 {
            if let view = window.contentView.flatMap(search) { return view }
            try? await Task.sleep(for: .milliseconds(5))
        }
        return nil
    }

    private func milliseconds(_ duration: Duration) -> Double { duration / .milliseconds(1) }

    private func check(_ name: String, _ value: Double, atMost limit: Double, _ unit: String) -> Bool {
        let isFine = value <= limit
        print(String(format: "%@ %@: %.1f %@ (limit %.0f %@)", isFine ? "ok  " : "FAIL", name, value, unit, limit, unit))
        return isFine
    }
}
