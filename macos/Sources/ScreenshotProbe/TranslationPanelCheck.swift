import AppKit
import Export
import ScreenshotCore
import ScreenshotKit
@testable import ScreenshotAgent

/// Writes pictures of translations on the made-up screen: the panel, the bar, the card, and everything the bar can say.
final class TranslationPanelCheck {
    /// Has a model that everything is said about, but no key.
    private struct Planner: TranslationPlanning {
        let model: TranslationPlan.Model

        func plan(for content: ImageContent, app: String?) -> TranslationPlan {
            let region = CGRect(x: 0, y: 0, width: content.region.width, height: content.region.height)
            var job = TranslateJob(region: region, scale: content.scale, target: "zh-Hant", second: "en")
            if case .used(.service(let service)) = model { job.model = ModelAccess(service, .messages, endpoint: "https://api.example.com") }
            return TranslationPlan(job: job, model: model)
        }
    }

    private static let refined = StageTranslator.Ending.outcome(TranslationOutcome(isRefined: true))

    private let folder: URL
    private let stage = Stage()
    private let preferences: Preferences
    private let pasteboard = NSPasteboard(name: NSPasteboard.Name("screenshot-probe-\(getpid())"))
    /// Everything that a translation has shown, from the back to the front.
    private var panels: [NSPanel] = []

    init(folder: URL) {
        self.folder = folder
        let suite = "io.github.zoefix.screenshot.probe"
        UserDefaults.standard.removePersistentDomain(forName: suite)
        preferences = Preferences(suite: suite)
    }

    func run() async throws {
        defer { pasteboard.releaseGlobally() }
        let area = StageScene.selection, display = stage.display.frame
        for (look, suffix) in [(NSAppearance.Name.aqua, ""), (.darkAqua, "-dark")] {
            NSApp.appearance = NSAppearance(named: look)
            try await scene("t1-panel" + suffix, area)
            try await scene("t2-both" + suffix, area, .outcome(TranslationOutcome()), model: .unwanted) { $0.change(to: .both) }
            try await scene("t3-card" + suffix, area) { $0.openCard(of: 5) }
            try await messages("t4-messages" + suffix)
        }
        try await scene("t5-narrow", StageScene.button.insetBy(dx: -24, dy: -16))
        try await scene("t6-screen", display)
        try await scene("t7-reading", area, .reading)
        try await scene("t8-refining", area, .refining) { $0.perform(.walk(1)) }
        try await leftovers()
    }

    // MARK: Scenes

    private var environment: TranslationEnvironment {
        let frame = stage.display.frame
        let display = TranslationScreen(
            frame: frame, usable: frame, free: CGRect(x: 0, y: 32, width: frame.width, height: frame.height - 32 - 70))
        return TranslationEnvironment(
            screen: { _ in display }, pointer: { CGPoint(x: display.frame.midX, y: display.frame.midY) },
            present: { [weak self] panel, _ in self?.panels.append(panel) }, focus: { _ in })
    }

    private func desk(
        _ area: CGRect, _ ending: StageTranslator.Ending, _ model: TranslationPlan.Model = .used(.service(.anthropic))
    ) throws -> TranslationDesk {
        let client = StageTranslator(try StageTranslation(of: area, scale: stage.display.scale), ending)
        return TranslationDesk(
            preferences: preferences, planner: Planner(model: model), client: client, pasteboard: pasteboard, environment: environment)
    }

    private func scene(
        _ name: String, _ area: CGRect, _ ending: StageTranslator.Ending = TranslationPanelCheck.refined,
        model: TranslationPlan.Model = .used(.service(.anthropic)), _ act: (TranslationController) -> Void = { _ in }
    ) async throws {
        let frames = try await stage.source.capture([stage.display], options: CaptureOptions()), desk = try desk(area, ending, model)
        try desk.open(ContentLoader(source: stage.source, options: CaptureOptions()).content(of: area, in: frames))
        try await Task.sleep(for: .seconds(0.6))
        if let controller = desk.current { act(controller) }
        try await Task.sleep(for: .seconds(0.5))
        let shown = panels.compactMap { panel in
            panel.contentView.map { (view: $0, place: Desktop.flipped(panel.frame), hasShadow: panel.hasShadow) }
        }
        for panel in panels { panel.contentView = nil }
        try await save(name, on: frames[0].picture) { desktop in
            for (view, place, hasShadow) in shown {
                view.frame = place
                desktop.addSubview(view)
                if hasShadow { view.shadow = Self.shadow }
            }
        }
        desk.current?.close(isAnimated: false)
        panels = []
    }

    /// Like that of a window.
    private static var shadow: NSShadow {
        let shadow = NSShadow()
        shadow.shadowColor = .black.withAlphaComponent(0.45)
        shadow.shadowBlurRadius = 40
        shadow.shadowOffset = CGSize(width: 0, height: -18)
        return shadow
    }

    /// Everything the bar can say, one below the other.
    private func messages(_ name: String) async throws {
        let states: [TranslationStatus] = [
            .reading, .translating, .refining(.service(.openAI)), .waiting(.service(.openAI), seconds: 12), .done(nil), .done(.service(.openAI)), .notice(.noText),
            .notice(.nothingToDo), .notice(.missingLanguages(source: "ja", target: "zh-Hant")), .notice(.secrets(2)),
            .notice(.incomplete(.service(.gemini))), .notice(.excluded), .notice(.model(.badKey, .service(.openAI))), .notice(.model(.noCredit, .service(.openAI))),
            .notice(.model(.unknownModel, .service(.custom))), .notice(.model(.unreachable, .service(.openAI))), .notice(.model(.unreachable, .service(.ollama))), .notice(.failed),
            .refining(.assistant(.codex)), .notice(.model(.signedOut, .assistant(.dsh))),
        ]
        let frames = try await stage.source.capture([stage.display], options: CaptureOptions())
        try await save(name, on: frames[0].picture) { desktop in
            for (index, status) in states.enumerated() {
                let bar = TranslationBar { NSMenu() }
                bar.show(
                    TranslationBar.State(
                        mode: index == 0 ? .original : index == 1 ? .both : .translation, status: status,
                        source: index == 0 ? nil : TranslationLanguages.name(of: "en"), target: TranslationLanguages.name(of: "zh-Hant"),
                        hasPicture: index > 1, hasText: index > 0),
                    isAnimated: false)
                // The last ones have hardly any room.
                let size = bar.fit(into: index < states.count - 2 ? desktop.bounds.width : 560)
                let corner = CGPoint(x: ((desktop.bounds.width - size.width) / 2).rounded(), y: 16 + 48 * CGFloat(index))
                bar.frame = CGRect(origin: corner, size: size)
                desktop.addSubview(bar)
            }
        }
    }

    /// Glass shows what is behind it only in its own window, so everything goes into one, in front of the made-up screen.
    private func save(_ name: String, on picture: Bitmap, _ fill: (NSView) -> Void) async throws {
        let size = stage.display.frame.size
        let window = NSWindow(
            contentRect: CGRect(origin: CGPoint(x: 60, y: 60), size: size), styleMask: .borderless, backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.level = Stage.level
        window.ignoresMouseEvents = true
        let desktop = FlippedView(frame: CGRect(origin: .zero, size: size))
        desktop.wantsLayer = true
        desktop.layer?.contents = picture.surface
        window.contentView = desktop
        fill(desktop)
        window.orderBack(nil)
        try await Task.sleep(for: .seconds(1))
        try await WindowPicture.save(window, to: folder.appending(path: name + ".png"))
        window.orderOut(nil)
        desktop.subviews.forEach { $0.removeFromSuperview() }
        window.contentView = nil
        window.close()
    }

    // MARK: Memory

    /// A hundred translations, each opened, looked at from every side and closed again.
    private func leftovers() async throws {
        let area = StageScene.selection, desk = try desk(area, Self.refined)
        func translate() async throws {
            let frames = try await stage.source.capture([stage.display], options: CaptureOptions())
            try desk.open(ContentLoader(source: stage.source, options: CaptureOptions()).content(of: area, in: frames))
            try await Task.sleep(for: .milliseconds(40))
            desk.current?.change(to: .both)
            desk.current?.openCard(of: 3)
            desk.current?.close(isAnimated: false)
            panels = []
        }
        for _ in 0..<5 { try await translate() }
        try await Task.sleep(for: .seconds(1))
        let start = Footprint.megabytes
        for _ in 0..<100 { try await translate() }
        try await Task.sleep(for: .seconds(2))
        let growth = Footprint.megabytes - start
        print(String(format: "100 translations: growth %.1f MB, %@", growth, growth <= 5 ? "fine" : "TOO MUCH"))
    }
}
