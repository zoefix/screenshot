import AppKit
import ScreenshotCore
import ScreenshotKit
import SwiftUI
@testable import Canvas
@testable import ScreenshotAgent
@testable import StudioUI

/// Writes pictures of everything that is on the screen during a recording, above something light and above something dark.
/// Nothing is recorded, and what the camera sees is drawn.
final class RecordingCheck {
    /// The window on the desk, and what seems to be recorded: a little more than that.
    private static let window = CGRect(x: 250, y: 90, width: 900, height: 600)
    private static let area = window.insetBy(dx: -12, dy: -12)

    private let folder: URL
    private let preferences: Preferences
    private let menus: RecordMenus
    private let person: Bitmap?
    /// Empty: the captures of whoever runs this are none of its business.
    private let captures = CaptureStore(
        root: FileManager.default.temporaryDirectory.appending(path: "screenshot-probe-recording-\(getpid())", directoryHint: .isDirectory))

    init(folder: URL) {
        self.folder = folder
        let suite = "io.github.zoefix.screenshot.probe"
        UserDefaults.standard.removePersistentDomain(forName: suite)
        preferences = Preferences(suite: suite)
        menus = RecordMenus(preferences: preferences, devices: CaptureDeviceList { nil })
        person = Self.drawPerson()
    }

    func run() async throws {
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: captures.root) }
        for look in [NSAppearance.Name.aqua, .darkAqua] {
            NSApp.appearance = NSAppearance(named: look)
            let isDark = look == .darkAqua, suffix = isDark ? "-dark" : ""
            try await ready(isDark, "r1-ready" + suffix)
            try await running(isDark, "r2-running" + suffix)
            try await typing(isDark, "r3-typing" + suffix)
            try await cameraWindow("r4-camera" + suffix)
            try await settings(RecordingPane(), height: 1500, "r5-settings" + suffix)
            try await settings(PrivacyPane(), height: 720, "r6-privacy" + suffix)
        }
    }

    // MARK: Scenes

    /// Before it begins: everything is off or on as it is for the first time, and the camera has just been switched on.
    private func ready(_ isDark: Bool, _ name: String) async throws {
        preferences[Key.recordCamera] = true
        preferences[Key.recordMicrophone] = true
        preferences[Key.recordClicks] = false
        preferences[Key.recordKeys] = .off
        let desk = Desk(isDark: isDark, window: Self.window), bar = RecordBar(preferences: preferences, menus: menus)
        bar.offerOptions()
        bar.show(level: 0.55)
        putFrame(on: desk, isRecording: false)
        put(bar, on: desk, top: Self.area.maxY + 10)
        putCamera(on: desk, .circle, nil)
        try await save(desk, name)
    }

    /// While it runs, with something drawn, a shortcut and the person in front of the Mac.
    private func running(_ isDark: Bool, _ name: String) async throws {
        preferences[Key.recordClicks] = true
        preferences[Key.recordKeys] = .shortcuts
        let desk = Desk(isDark: isDark, window: Self.window), bar = RecordBar(preferences: preferences, menus: menus)
        let board = DrawingBoard(in: Self.area, preferences: preferences)
        putFrame(on: desk, isRecording: true)
        bar.offerControls(sounds: [.system, .microphone])
        bar.show(RecordProgress(seconds: 225, bytes: 48_300_000, systemLevel: 0.3, microphoneLevel: 0.7), isPaused: false)
        bar.show(isDrawing: true)
        draw(on: desk, board)
        put(bar, on: desk, top: Self.area.maxY + 10)
        put(DrawingStrip(board), on: desk, top: Self.area.maxY + 76)
        putCamera(on: desk, .circle, person)
        putKeys(on: desk, [.shortcut(["⇧", "⌘", "P"])])
        try await save(desk, name)
    }

    /// Everything that is typed, the other shape, and a pause.
    private func typing(_ isDark: Bool, _ name: String) async throws {
        preferences[Key.recordKeys] = .all
        let desk = Desk(isDark: isDark, window: Self.window), bar = RecordBar(preferences: preferences, menus: menus)
        bar.offerControls(sounds: [.system])
        bar.show(RecordProgress(seconds: 3723, bytes: 1_248_300_000), isPaused: true)
        putFrame(on: desk, isRecording: true)
        put(bar, on: desk, top: Self.area.maxY + 10)
        putCamera(on: desk, .square, person)
        let typed = "Hello, Aurora".map { KeyStroke.text(String($0)) }
        putKeys(on: desk, typed + [.key("⌫"), .key("⌫"), .key("↩")])
        putKeys(on: desk, Array(repeating: .shortcut(["⌃", "⌥", "→"]), count: 3), raised: 90)
        try await save(desk, name)
    }

    /// The real window, for its shadow.
    private func cameraWindow(_ name: String) async throws {
        let panel = CameraPanel(in: Self.area, preferences: preferences)
        panel.show(person?.surface)
        panel.level = Stage.level
        panel.orderBack(nil)
        try await Task.sleep(for: .seconds(0.5))
        try await WindowPicture.save(panel, to: folder.appending(path: name + ".png"))
        panel.disappear()
    }

    /// With everything switched on and nothing allowed, which is the longest it can be.
    private func settings(_ pane: some View, height: CGFloat, _ name: String) async throws {
        preferences[Key.recordMicrophone] = true
        preferences[Key.recordCamera] = true
        preferences[Key.recordKeys] = .all
        preferences[Key.replay] = true
        preferences[Key.microphonePermission] = .granted
        preferences[Key.cameraPermission] = .denied
        preferences[Key.keysPermission] = .denied
        defer { for key in [Key.microphonePermission, Key.cameraPermission, Key.keysPermission] { preferences.reset(key) } }
        let studio = Studio(preferences: preferences, service: NoUpdates(), captures: captures) { _ in }
        let content = pane.environment(studio).environment(\.locale, Locale(identifier: Localization.current)).environment(\.controlActiveState, .key)
        let window = NSWindow(contentRect: CGRect(x: 60, y: 60, width: 640, height: height), styleMask: .borderless, backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.contentView = NSHostingView(rootView: content)
        try await show(window, name)
    }

    // MARK: Parts

    private func putFrame(on desk: Desk, isRecording: Bool) {
        let view = RecordFrameView(Self.area)
        view.frame = desk.bounds
        view.show(isRecording: isRecording)
        desk.addSubview(view)
    }

    /// What is in a panel, in the middle of the desk. That way its glass has something behind it.
    private func put(_ panel: NSPanel, on desk: Desk, top: CGFloat) {
        guard let content = panel.contentView else { return }
        panel.contentView = nil
        content.appearance = NSAppearance(named: .darkAqua)
        let size = content.fittingSize
        desk.addSubview(content)
        content.frame = CGRect(x: (Self.area.midX - size.width / 2).rounded(), y: top, width: size.width, height: size.height)
    }

    private func putCamera(on desk: Desk, _ shape: CameraShape, _ picture: Bitmap?) {
        let view = CameraView(), place = CameraPlace(in: Self.area, size: 144, corner: .bottomRight)
        view.frame = place.frame
        desk.addSubview(view)
        view.show(shape, isMirrored: true, isAnimated: false)
        if let picture { view.show(picture.surface) }
    }

    private func putKeys(on desk: Desk, _ strokes: [KeyStroke], raised: CGFloat = 0) {
        let view = KeyLineView(side: 42)
        var line = KeyLine()
        for stroke in strokes { line.add(stroke) }
        view.show(line.parts)
        let size = view.fittingSize
        let origin = CGPoint(x: (Self.area.midX - size.width / 2).rounded(), y: Self.area.maxY - size.height - 24 - raised)
        view.frame = CGRect(origin: origin, size: size)
        desk.addSubview(view)
    }

    private func draw(on desk: Desk, _ board: DrawingBoard) {
        let view = DrawingView(controller: board.controller, size: Self.area.size)
        view.frame = Self.area
        desk.addSubview(view)
        /// The points are those of the window.
        func stroke(_ tool: MarkTool, _ points: [CGPoint]) {
            let points = points.map { CGPoint(x: $0.x + Self.window.minX - Self.area.minX, y: $0.y + Self.window.minY - Self.area.minY) }
            board.choose(tool)
            guard let first = points.first else { return }
            _ = board.controller.pointerDown(at: first)
            for point in points.dropFirst() { board.controller.pointerDragged(to: point, proportional: false, fromCenter: false) }
            board.controller.pointerUp()
            board.document.select(id: nil)
        }
        stroke(.highlighter, [CGPoint(x: 52, y: 160), CGPoint(x: 180, y: 158), CGPoint(x: 312, y: 160)])
        stroke(.rectangle, [CGPoint(x: 782, y: 314), CGPoint(x: 824, y: 410)])
        stroke(.arrow, [CGPoint(x: 660, y: 206), CGPoint(x: 774, y: 316)])
        board.choose(.pen)
        board.choose(color: 0x0A84FF)
        var line: [CGPoint] = []
        for step in 0...40 {
            let way = CGFloat(step)
            line.append(CGPoint(x: 52 + way * 3.7, y: 526 + sin(way / 3) * 4))
        }
        stroke(.pen, line)
        view.refresh()
    }

    private func save(_ desk: Desk, _ name: String) async throws {
        let place = CGRect(origin: CGPoint(x: 60, y: 60), size: Stage.size)
        let window = NSWindow(contentRect: place, styleMask: .borderless, backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.contentView = desk
        try await show(window, name)
    }

    private func show(_ window: NSWindow, _ name: String) async throws {
        window.level = Stage.level
        window.orderBack(nil)
        try await Task.sleep(for: .seconds(0.7))
        try await WindowPicture.save(window, to: folder.appending(path: name + ".png"))
        window.contentView = nil
        window.close()
    }

    /// Somebody who has never existed, a little to the left, so that a mirrored picture can be told from the original.
    private static func drawPerson() -> Bitmap? {
        let size = CGSize(width: 1280, height: 720)
        guard let space = CGColorSpace(name: CGColorSpace.sRGB),
              let picture = Bitmap(width: Int(size.width), height: Int(size.height), colorSpace: space) else { return nil }
        picture.write { bytes, stride in
            guard let context = CGContext(
                data: bytes, width: Int(size.width), height: Int(size.height), bitsPerComponent: 8, bytesPerRow: stride, space: space,
                bitmapInfo: Bitmap.info.rawValue) else { return }
            NSGraphicsContext.saveGraphicsState()
            defer { NSGraphicsContext.restoreGraphicsState() }
            NSGraphicsContext.current = NSGraphicsContext(cgContext: context, flipped: false)
            NSGradient(starting: .systemTeal, ending: .systemIndigo)?.draw(in: CGRect(origin: .zero, size: size), angle: 60)
            NSColor(white: 1, alpha: 0.25).setFill()
            NSBezierPath(roundedRect: CGRect(x: 820, y: 380, width: 220, height: 240), xRadius: 18, yRadius: 18).fill()
            NSColor(srgbRed: 0.16, green: 0.2, blue: 0.34, alpha: 1).setFill()
            NSBezierPath(ovalIn: CGRect(x: 330, y: -260, width: 560, height: 520)).fill()
            NSColor(srgbRed: 0.96, green: 0.8, blue: 0.68, alpha: 1).setFill()
            NSBezierPath(ovalIn: CGRect(x: 480, y: 210, width: 260, height: 320)).fill()
            NSColor(srgbRed: 0.24, green: 0.16, blue: 0.12, alpha: 1).setFill()
            NSBezierPath(roundedRect: CGRect(x: 462, y: 420, width: 296, height: 150), xRadius: 75, yRadius: 75).fill()
        }
        return picture
    }
}

/// The made-up desktop. The dark one is the same with little light.
private final class Desk: NSView {
    private let isDark: Bool
    private let place: CGRect

    override var isFlipped: Bool { true }

    init(isDark: Bool, window: CGRect) {
        self.isDark = isDark
        place = window
        super.init(frame: CGRect(origin: .zero, size: Stage.size))
        wantsLayer = true
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    override func draw(_ dirtyRect: NSRect) {
        StageScene.draw(in: bounds, window: place)
        guard isDark else { return }
        NSColor.black.withAlphaComponent(0.76).setFill()
        bounds.fill(using: .sourceOver)
    }
}

private nonisolated struct NoUpdates: UpdateService {
    func check() -> AsyncStream<UpdateEvent> { AsyncStream { $0.finish() } }
    func install(_ release: ReleaseInfo) -> AsyncStream<UpdateEvent> { AsyncStream { $0.finish() } }
}
