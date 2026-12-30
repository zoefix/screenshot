import AppKit
import Export
import ScreenshotCore
import ScreenshotKit
@testable import ScreenshotAgent

/// A made-up desktop: enough structure for element detection, windows that never existed.
final class Stage {
    static let size = CGSize(width: 1440, height: 900)
    /// Behind everything else: nobody working on this Mac should notice.
    static let level = NSWindow.Level(rawValue: Int(CGWindowLevelForKey(.desktopIconWindow)) + 1)
    let display: Display
    let source: StageSource
    var pointer = CGPoint(x: 700, y: 400)

    init(scale: CGFloat = 2, size: CGSize = Stage.size) {
        display = Display(id: CGMainDisplayID(), frame: CGRect(origin: .zero, size: size), scale: scale)
        source = StageSource(display: display)
    }

    var environment: CaptureEnvironment {
        CaptureEnvironment(
            screens: { [display] in [SelectionScreen(display: display, windowFrame: CGRect(origin: CGPoint(x: 60, y: 60), size: display.frame.size))] },
            pointer: { [weak self] in self?.pointer ?? .zero },
            present: { panel, _ in
                panel.level = Self.level
                panel.ignoresMouseEvents = true
                panel.orderBack(nil)
            })
    }

    func event(
        _ type: NSEvent.EventType, at location: CGPoint = .zero, in window: NSWindow? = nil, clicks: Int = 1,
        flags: NSEvent.ModifierFlags = []
    ) -> NSEvent {
        NSEvent.mouseEvent(
            with: type, location: location, modifierFlags: flags, timestamp: 0, windowNumber: window?.windowNumber ?? 0, context: nil,
            eventNumber: 0, clickCount: clicks, pressure: 1)!
    }

    func drag(_ session: SelectionSession, from start: CGPoint, to end: CGPoint, steps: Int = 12) {
        pointer = start
        session.pointerMoved(event(.mouseMoved))
        session.pointerDown(event(.leftMouseDown))
        for step in 1...steps {
            let part = CGFloat(step) / CGFloat(steps)
            pointer = CGPoint(x: start.x + (end.x - start.x) * part, y: start.y + (end.y - start.y) * part)
            session.pointerDragged(event(.leftMouseDragged))
        }
        session.pointerUp(event(.leftMouseUp))
    }

    func click(_ session: SelectionSession, at point: CGPoint) {
        pointer = point
        session.pointerMoved(event(.mouseMoved))
        session.pointerDown(event(.leftMouseDown))
        session.pointerUp(event(.leftMouseUp))
    }

    func press(_ session: SelectionSession, _ key: Int, _ characters: String = "") {
        let event = NSEvent.keyEvent(
            with: .keyDown, location: .zero, modifierFlags: [], timestamp: 0, windowNumber: 0, context: nil, characters: characters,
            charactersIgnoringModifiers: characters, isARepeat: false, keyCode: UInt16(key))!
        _ = session.keyPressed(event)
    }
}

nonisolated struct StageSource: ScreenSource {
    static let window = CGRect(x: 250, y: 110, width: 900, height: 600)
    /// Mapped from a file, so that the made-up screen does not count as memory of the app.
    private let pixels: Data
    let display: Display

    @MainActor
    init(display: Display) {
        self.display = display
        let picture = Self.draw(display)
        let file = FileManager.default.temporaryDirectory.appending(path: "screenshot-stage-\(getpid())")
        FileManager.default.createFile(atPath: file.path, contents: nil)
        let handle = try! FileHandle(forWritingTo: file)
        picture.read { image in
            for row in 0..<image.height { write(handle.fileDescriptor, image.data + row * image.stride, image.width * 4) }
        }
        try! handle.close()
        pixels = try! Data(contentsOf: file, options: .alwaysMapped)
        try? FileManager.default.removeItem(at: file)
    }

    /// A fresh copy each time, as the system hands out a fresh picture for every capture.
    func capture(_ displays: [Display], options: CaptureOptions) async throws -> [Frame] {
        let width = Int(display.frame.width * display.scale), height = Int(display.frame.height * display.scale)
        guard let copy = Bitmap(width: width, height: height, colorSpace: Self.colorSpace) else { throw ExportError.memory }
        pixels.withUnsafeBytes { source in
            copy.write { bytes, stride in
                for row in 0..<height { memcpy(bytes + row * stride, source.baseAddress! + row * width * 4, width * 4) }
            }
        }
        return [Frame(display: display, picture: copy)]
    }

    private static let colorSpace = CGColorSpace(name: CGColorSpace.displayP3)!

    func capture(window: CGWindowID, options: CaptureOptions) async throws -> WindowShot { throw CaptureError.windowGone }

    func windows() -> [WindowInfo] { [WindowInfo(id: 1, frame: Self.window, appName: "Aurora", processID: 1)] }

    @MainActor
    private static func draw(_ display: Display) -> Bitmap {
        let pixels = CGSize(width: display.frame.width * display.scale, height: display.frame.height * display.scale)
        let space = colorSpace
        let picture = Bitmap(width: Int(pixels.width), height: Int(pixels.height), colorSpace: space)!
        picture.write { bytes, stride in
            let context = CGContext(
                data: bytes, width: Int(pixels.width), height: Int(pixels.height), bitsPerComponent: 8, bytesPerRow: stride, space: space,
                bitmapInfo: Bitmap.info.rawValue)!
            context.translateBy(x: 0, y: pixels.height)
            context.scaleBy(x: display.scale, y: -display.scale)
            NSGraphicsContext.saveGraphicsState()
            NSGraphicsContext.current = NSGraphicsContext(cgContext: context, flipped: true)
            StageScene.draw(in: CGRect(origin: .zero, size: display.frame.size), window: window)
            NSGraphicsContext.restoreGraphicsState()
        }
        return picture
    }
}
