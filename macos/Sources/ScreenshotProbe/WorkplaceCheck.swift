import AppKit
import Export
import ScreenshotCore
import ScreenshotKit
import SwiftUI
@testable import Canvas
@testable import ScreenshotAgent
@testable import StudioUI

/// Writes pictures of the history, the editor and translations, with captures that were never taken.
final class WorkplaceCheck {
    private let folder: URL
    private let stage = Stage()
    private let preferences: Preferences
    private let store = CaptureStore(
        root: FileManager.default.temporaryDirectory.appending(path: "screenshot-probe-history-\(getpid())", directoryHint: .isDirectory))

    init(folder: URL) {
        self.folder = folder
        let suite = "io.github.zoefix.screenshot.probe"
        UserDefaults.standard.removePersistentDomain(forName: suite)
        preferences = Preferences(suite: suite)
    }

    func run() async throws {
        defer { try? FileManager.default.removeItem(at: store.root) }
        try await history("h0-empty")
        let marked = try await fill()
        for (look, suffix) in [(NSAppearance.Name.aqua, ""), (.darkAqua, "-dark")] {
            NSApp.appearance = NSAppearance(named: look)
            try await history("h1-grid" + suffix)
            try await history("h2-large" + suffix) { model in
                model.select([marked])
                model.view()
            }
            // Without the clipboard, which belongs to whoever runs this.
            try await history("h3-text" + suffix) { model in
                model.select([marked])
                model.view()
                while model.viewer.picture == nil { try? await Task.sleep(for: .milliseconds(20)) }
                model.viewer.text.isLit = true
                _ = await model.viewer.readText()
            }
            try await editor(marked, "e4-text" + suffix) { _ = await $0.lightText() }
            try await editor(marked, "e1-marks" + suffix) { $0.controller.choose(.arrow) }
            try await editor(marked, "e2-crop" + suffix) { model in
                model.beginCropping()
                model.crop?.choose(.wide)
            }
        }
        try await editor(marked, "e3-backdrop") { $0.style = .backdrop }
        try await TranslationPanelCheck(folder: folder).run()
    }

    // MARK: Captures

    /// Returns the one with marks.
    private func fill() async throws -> String {
        let frame = try await stage.source.capture([stage.display], options: CaptureOptions())
        let loader = ContentLoader(source: stage.source, options: CaptureOptions())
        let samples: [(CGRect, String?, OutputStyle, CaptureEntry.Kind, Double)] = [
            (StageScene.selection, "Aurora", .transparent, .selection, 0.4), (StageScene.card, "Aurora", .transparent, .selection, 2),
            (StageSource.window, "Safari", .transparent, .window, 5), (StageScene.button.insetBy(dx: -30, dy: -20), "Notes", .plain, .selection, 26),
            (stage.display.frame, nil, .plain, .display, 27), (CGRect(x: 280, y: 280, width: 460, height: 260), "Aurora", .backdrop, .selection, 30),
            (CGRect(x: 780, y: 170, width: 340, height: 400), "Safari", .transparent, .selection, 98), (CGRect(x: 250, y: 110, width: 900, height: 60), "Notes", .plain, .selection, 99),
        ]
        var marked = ""
        for (index, (area, app, style, kind, hours)) in samples.enumerated() {
            let content = try loader.content(of: area, in: frame).cut(), marks = index == 0 ? drawn(on: content) : nil
            let entry = CaptureEntry(
                date: Date(timeIntervalSinceNow: -hours * 3600), kind: kind, appName: app, width: content.region.width, height: content.region.height,
                scale: content.scale, isShaped: false, style: style, hasMarks: marks != nil)
            try await HistoryWriter(store: store, preferences: preferences, style: style).write(entry, content, marks: marks)
            if marks != nil { marked = entry.id }
        }
        return marked
    }

    private func drawn(on content: ImageContent) -> MarkDocument {
        let document = MarkDocument.forPicture(width: content.size.width, height: content.size.height)
        func draw(_ tool: MarkTool, _ start: CGPoint, _ end: CGPoint, _ change: (inout MarkStyle) -> Void = { _ in }) {
            var style = markStyle(tool: tool)
            change(&style)
            document.begin(tool: tool, style: style, at: MarkPoint(start))
            document.drag(to: MarkPoint(end), modifiers: MarkModifiers(proportional: false, fromCenter: false))
            _ = document.finish()
        }
        draw(.redaction, CGPoint(x: 30, y: 66), CGPoint(x: 200, y: 92))
        draw(.highlighter, CGPoint(x: 290, y: 246), CGPoint(x: 470, y: 246)) { $0.size = 18 }
        draw(.rectangle, CGPoint(x: 762, y: 240), CGPoint(x: 804, y: 332))
        draw(.arrow, CGPoint(x: 560, y: 400), CGPoint(x: 740, y: 300)) { $0.line = .bent }
        draw(.counter, CGPoint(x: 783, y: 218), CGPoint(x: 783, y: 218))
        return document
    }

    // MARK: Windows

    private func history(_ name: String, _ act: (HistoryModel) async -> Void = { _ in }) async throws {
        let studio = Studio(preferences: preferences, service: UpdaterClient(), captures: store, reader: LocalReader()) { _ in }, model = HistoryModel(studio)
        let window = HistoryWindow(model, equip(HistoryView(model: model), studio))
        window.setFrameAutosaveName("")
        try await save(window, name) {
            for _ in 0..<100 where model.days == nil { try? await Task.sleep(for: .milliseconds(20)) }
            await act(model)
        }
    }

    private func editor(_ id: String, _ name: String, _ act: (EditorModel) async -> Void) async throws {
        let studio = Studio(preferences: preferences, service: UpdaterClient(), captures: store, reader: LocalReader()) { _ in }
        guard let model = EditorModel(id, store: store, preferences: preferences, reader: LocalReader()) else { throw ExportError.unreadable }
        try await save(EditorWindow(model, equip(EditorView(model: model), studio), beside: nil), name) {
            for _ in 0..<200 where model.phase == .loading { try? await Task.sleep(for: .milliseconds(20)) }
            try? await Task.sleep(for: .milliseconds(300))
            await act(model)
        }
    }

    private func equip(_ content: some View, _ studio: Studio) -> some View {
        content.environment(studio).environment(\.locale, Locale(identifier: Localization.current)).environment(\.controlActiveState, .key)
    }

    private func save(_ window: NSWindow, _ name: String, _ prepare: () async -> Void) async throws {
        window.level = Stage.level
        window.orderBack(nil)
        await prepare()
        try await Task.sleep(for: .seconds(1.2))
        try await WindowPicture.save(window, to: folder.appending(path: name + ".png"))
        window.contentViewController = nil
        window.close()
    }
}
