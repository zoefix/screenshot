import AppKit
import ImageIO
import ScreenCaptureKit
import ScreenshotKit
import UniformTypeIdentifiers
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
        try await thumbnails()
        try await outputs()
    }

    /// Finished images in every style, as they end up on the clipboard.
    private func outputs() async throws {
        let frames = try await stage.source.capture([stage.display], options: CaptureOptions())
        let content = try ContentLoader(source: stage.source, options: CaptureOptions()).content(of: StageScene.selection, in: frames)
        for style in OutputStyle.allCases {
            let exporter = ImageExporter(settings: ExportSettings(preferences, style: style), encoder: InProcessEncoder())
            try await exporter.png(exporter.prepare(content)).write(to: folder.appending(path: "output-\(style.rawValue).png"))
        }
    }

    private func selection(_ name: String, pointer: CGPoint, _ act: (SelectionSession) -> Void) async throws {
        stage.pointer = pointer
        let environment = stage.environment
        let frames = try await stage.source.capture([stage.display], options: CaptureOptions())
        let session = SelectionSession(
            environment: environment, screens: environment.screens(), frames: frames, windows: stage.source.windows(), preferences: preferences
        ) { _ in }
        session.begin()
        try await Task.sleep(for: .seconds(0.6))
        act(session)
        try await Task.sleep(for: .seconds(0.7))
        if let window = session.views.first?.window { try await save(window, name) }
        session.cancel()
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
