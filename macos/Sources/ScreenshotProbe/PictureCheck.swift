import AppKit
import Export
import ImageIO
import ScreenCaptureKit
import ScreenshotCore
import ScreenshotKit
import UniformTypeIdentifiers
@testable import Canvas
@testable import ReaderKit
@testable import ScreenshotAgent

/// Writes pictures of every state of the selection and of the thumbnails, for a look at the design. Captures only
/// windows of this process, which needs no permission.
final class PictureCheck {
    private let folder: URL
    private let stage = Stage()
    private let preferences: Preferences

    init(folder: URL) {
        self.folder = folder
        let suite = "io.github.zoefix.screenshot.probe"
        UserDefaults.standard.removePersistentDomain(forName: suite)
        preferences = Preferences(suite: suite)
    }

    func run() async throws {
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        try await selection("1-window", pointer: CGPoint(x: 640, y: 660)) { _ in }
        try await selection("2-card", pointer: CGPoint(x: StageScene.card.midX, y: 250)) { _ in }
        try await selection("3-button", pointer: CGPoint(x: StageScene.button.midX, y: StageScene.button.midY)) { session in
            stage.press(session, KeyCode.tab)
        }
        try await selection("4-selected", pointer: CGPoint(x: 700, y: 500)) { session in
            stage.drag(session, from: StageScene.selection.origin, to: CGPoint(x: StageScene.selection.maxX, y: StageScene.selection.maxY))
        }
        try await selection("5-plain", pointer: CGPoint(x: 700, y: 500)) { session in
            stage.drag(session, from: CGPoint(x: 780, y: 170), to: CGPoint(x: 1120, y: 570))
            stage.press(session, 3, "f")
            stage.press(session, 3, "f")
        }
        try await selection("13-keys", pointer: CGPoint(x: 700, y: 500)) { session in
            stage.drag(session, from: StageScene.selection.origin, to: CGPoint(x: StageScene.selection.maxX, y: StageScene.selection.maxY))
            stage.press(session, 44, "?")
        }
        try await selection("14-read", pointer: CGPoint(x: 700, y: 330), purpose: .text) { _ in }
        try await marks()
        try await thumbnails()
        try await panels()
        try await outputs()
    }

    /// Every tool in use, then the finished image of the same selection to compare with.
    private func marks() async throws {
        var finished: [Selection] = []
        try await selection("8-marks", pointer: CGPoint(x: 700, y: 500), onFinish: { finished += [$0].compactMap { $0 } }) { session in
            let area = StageScene.selection
            stage.drag(session, from: area.origin, to: CGPoint(x: area.maxX, y: area.maxY))
            stage.press(session, 23, "5")
            stage.drag(session, from: CGPoint(x: 556, y: 412), to: CGPoint(x: 742, y: 414))
            stage.press(session, 18, "1")
            stage.drag(session, from: CGPoint(x: 604, y: 452), to: CGPoint(x: 566, y: 426))
            stage.press(session, 22, "6")
            stage.click(session, at: CGPoint(x: 612, y: 452))
            type("Only what changed", in: session)
            stage.press(session, 19, "2")
            stage.drag(session, from: CGPoint(x: 1034, y: 410), to: CGPoint(x: 1072, y: 498))
            stage.press(session, 26, "7")
            stage.click(session, at: CGPoint(x: 1053, y: 388))
            stage.press(session, 28, "8")
            stage.drag(session, from: CGPoint(x: 296, y: 232), to: CGPoint(x: 470, y: 262))
            stage.press(session, 18, "1")
        }
        try await selection("9-spotlight", pointer: CGPoint(x: 700, y: 500), onFinish: { finished += [$0].compactMap { $0 } }) { session in
            let area = StageScene.selection
            stage.drag(session, from: area.origin, to: CGPoint(x: area.maxX, y: area.maxY))
            stage.press(session, 25, "9")
            stage.drag(session, from: CGPoint(x: 292, y: 290), to: CGPoint(x: 720, y: 350))
            stage.press(session, 29, "0")
            stage.drag(session, from: CGPoint(x: 1053, y: 450), to: CGPoint(x: 1113, y: 450))
            stage.press(session, 23, "5")
            stage.drag(session, from: CGPoint(x: 345, y: 305), to: CGPoint(x: 560, y: 306))
            stage.press(session, 22, "6")
        }
        for (index, selection) in finished.enumerated() {
            let content = try await ContentLoader(source: stage.source, options: CaptureOptions()).load(selection)
            let exporter = ImageExporter(settings: ExportSettings(preferences, style: .transparent), encoder: InProcessEncoder())
            try await exporter.png(exporter.prepare(content.finished())).write(to: folder.appending(path: "output-marks-\(index + 1).png"))
        }
    }

    private func type(_ text: String, in session: SelectionSession) {
        for view in session.views {
            guard let editor = view.subviews.compactMap({ $0 as? MarkTextEditor }).first else { continue }
            editor.insertText(text, replacementRange: editor.selectedRange())
            editor.cancelOperation(nil)
        }
    }

    private func panels() async throws {
        let area = StageScene.selection
        let text = TextPanel(beside: area, seconds: 60)
        text.show(.found(ReadResult(
            text: "Connect a project\nPoint Aurora at any folder. It rebuilds only what you touched. More at https://aurora.example/start.",
            layout: "Connect a project\n\nPoint Aurora at any folder.\nIt rebuilds only what you touched.",
            codes: [FoundCode(text: "https://aurora.example/docs", isQR: true, area: .zero)])))
        try await show(text, "10-text")
        let scroll = ScrollPanel(beside: area)
        scroll.show(.scrolling(StitchProgress(result: .appended, length: 5240, position: 4300)), isHorizontal: false)
        let frames = try await stage.source.capture([stage.display], options: CaptureOptions())
        let content = try ContentLoader(source: stage.source, options: CaptureOptions()).content(of: StageScene.card, in: frames)
        if let preview = content.preview(fitting: ScrollPanel.previewPixels) { scroll.show(preview) }
        try await show(scroll, "11-scroll")
        scroll.canPlay = true
        scroll.show(isPlaying: true)
        try await show(scroll, "11-scroll-playing")
        scroll.show(isPlaying: false, because: .covered)
        try await show(scroll, "11-scroll-stopped")
        try await show(PinPanel(try content.cut()), "12-pin")
        try await pinnedText()
    }

    /// Text that is being read, that was found, and that is selected in a pinned image.
    private func pinnedText() async throws {
        let frames = try await stage.source.capture([stage.display], options: CaptureOptions())
        let content = try ContentLoader(source: stage.source, options: CaptureOptions()).content(of: StageScene.selection, in: frames).cut()
        let waiting = PinPanel(content), found = PinPanel(content), selected = PinPanel(content)
        waiting.beginReading()
        try await show(waiting, "15-pin-reading")
        let job = ReadJob(region: CGRect(x: 0, y: 0, width: content.region.width, height: content.region.height), scale: content.scale, findsWords: true)
        let result = try await LocalReader().read(content.picture, job: job)
        found.beginReading()
        found.show(PictureText(result))
        try await show(found, "16-pin-text")
        selected.beginReading()
        selected.show(PictureText(result))
        selected.orderBack(nil)
        if let view = selected.contentView?.subviews.compactMap({ $0 as? PictureTextView }).first {
            view.layoutSubtreeIfNeeded()
            func press(_ type: NSEvent.EventType, _ x: CGFloat, _ y: CGFloat) -> NSEvent {
                stage.event(type, at: view.convert(CGPoint(x: x * view.bounds.width, y: y * view.bounds.height), to: nil), in: selected)
            }
            view.mouseDown(with: press(.leftMouseDown, 0.08, 0.17))
            view.mouseDragged(with: press(.leftMouseDragged, 0.3, 0.36))
        }
        try await show(selected, "17-pin-selected")
    }

    private func show(_ panel: NSPanel, _ name: String) async throws {
        panel.level = Stage.level
        panel.alphaValue = 1
        if !NSScreen.screens.contains(where: { $0.frame.contains(panel.frame) }) { panel.setFrameOrigin(CGPoint(x: 120, y: 120)) }
        panel.orderBack(nil)
        try await Task.sleep(for: .seconds(0.5))
        try await save(panel, name)
        panel.orderOut(nil)
    }

    /// Finished images in every style, as they end up on the clipboard.
    private func outputs() async throws {
        let frames = try await stage.source.capture([stage.display], options: CaptureOptions())
        let content = try ContentLoader(source: stage.source, options: CaptureOptions()).content(of: StageScene.selection, in: frames)
        for style in OutputStyle.allCases {
            let exporter = ImageExporter(settings: ExportSettings(preferences, style: style), encoder: InProcessEncoder())
            try await exporter.png(exporter.prepare(content)).write(to: folder.appending(path: "output-\(style.rawValue).png"))
        }
        // Everything that can be around an image.
        preferences[Key.outputRatio] = .wide
        preferences[Key.watermark] = "aurora.example"
        for backdrop in [BackdropChoice.dusk, .paper] {
            preferences[Key.backdrop] = backdrop
            let exporter = ImageExporter(settings: ExportSettings(preferences, style: .backdrop), encoder: InProcessEncoder())
            try await exporter.png(exporter.prepare(content)).write(to: folder.appending(path: "output-watermark-\(backdrop.rawValue).png"))
        }
        preferences.reset(Key.outputRatio)
        preferences.reset(Key.watermark)
        preferences.reset(Key.backdrop)
    }

    private func selection(
        _ name: String, pointer: CGPoint, purpose: SelectionSession.Purpose = .image, onFinish: @escaping (Selection?) -> Void = { _ in },
        _ act: (SelectionSession) -> Void
    ) async throws {
        stage.pointer = pointer
        let environment = stage.environment
        let frames = try await stage.source.capture([stage.display], options: CaptureOptions())
        let session = SelectionSession(
            environment: environment, screens: environment.screens(), frames: frames, windows: stage.source.windows(), preferences: preferences,
            purpose: purpose, onFinish: onFinish)
        session.begin()
        try await Task.sleep(for: .seconds(0.6))
        act(session)
        try await Task.sleep(for: .seconds(0.7))
        if let window = session.views.first?.window { try await save(window, name) }
        if session.marks?.isEmpty == false { session.complete(.copy) } else { session.cancel() }
    }

    private func thumbnails() async throws {
        let frames = try await stage.source.capture([stage.display], options: CaptureOptions())
        let content = try ContentLoader(source: stage.source, options: CaptureOptions()).content(of: StageSource.window, in: frames)
        guard let image = content.preview(fitting: ThumbnailLayout.pixelLimit) else { return }
        let context = FileSaver.Context(date: Date(), appName: nil, width: 10, height: 10, kind: .selection)
        let thumbnail = Thumbnail(
            image: image, size: content.size, file: folder, savedFile: nil, context: context,
            settings: ExportSettings(preferences, style: .transparent), origin: .zero)
        for (name, isHovered) in [("6-thumbnail", false), ("7-thumbnail-hover", true)] {
            let panel = ThumbnailPanel(thumbnail, seconds: 60)
            let size = ThumbnailLayout.size(for: content.size)
            panel.setFrame(CGRect(x: 80, y: 80, width: size.width + 80, height: size.height + 80), display: true)
            panel.level = Stage.level
            panel.orderBack(nil)
            if isHovered { panel.content.mouseEntered(with: stage.event(.mouseMoved)) }
            try await Task.sleep(for: .seconds(0.5))
            try await save(panel, name)
            panel.close()
        }
    }

    private func save(_ window: NSWindow, _ name: String) async throws {
        try await WindowPicture.save(window, to: folder.appending(path: name + ".png"))
    }
}

/// Reads in this process. The service exists only inside of the app.
nonisolated struct LocalReader: TextReading {
    func read(_ bitmap: Bitmap, job: ReadJob) async throws -> ReadResult { try await ImageReader.read(bitmap.surface, job: job) }
}

enum WindowPicture {
    static func save(_ window: NSWindow, to file: URL) async throws {
        let content = try await SCShareableContent.currentProcess
        guard let match = content.windows.first(where: { $0.windowID == CGWindowID(window.windowNumber) }) else { throw CaptureError.windowGone }
        let configuration = SCScreenshotConfiguration()
        configuration.showsCursor = false
        let output = try await SCScreenshotManager.captureScreenshot(
            contentFilter: SCContentFilter(desktopIndependentWindow: match), configuration: configuration)
        guard let image = output.sdrImage,
              let destination = CGImageDestinationCreateWithURL(file as CFURL, UTType.png.identifier as CFString, 1, nil) else { return }
        CGImageDestinationAddImage(destination, image, nil)
        print(CGImageDestinationFinalize(destination) ? "wrote" : "failed", file.path)
    }
}
