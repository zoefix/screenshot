import CoreGraphics
import Export
import Foundation
import ScreenshotKit
@testable import ScreenshotAgent

nonisolated func solidPicture(_ width: Int, _ height: Int, _ color: UInt32, space: CFString = CGColorSpace.sRGB) -> Bitmap {
    let picture = Bitmap(width: width, height: height, colorSpace: CGColorSpace(name: space)!)!
    picture.write { bytes, stride in
        for y in 0..<height {
            let row = (bytes + y * stride).assumingMemoryBound(to: UInt32.self)
            for x in 0..<width { row[x] = color }
        }
    }
    return picture
}

/// Two displays side by side: a sharp one with a red picture and an ordinary one with a blue picture.
nonisolated struct FakeSource: ScreenSource {
    static let left = Display(id: 1, frame: CGRect(x: 0, y: 0, width: 400, height: 300), scale: 2)
    static let right = Display(id: 2, frame: CGRect(x: 400, y: 0, width: 400, height: 300), scale: 1)
    static let window = WindowInfo(id: 7, frame: CGRect(x: 50, y: 40, width: 200, height: 150), appName: "Notes", processID: 1)

    var windowShot: WindowShot?

    func capture(_ displays: [Display], options: CaptureOptions) async throws -> [Frame] {
        displays.map { display in
            let width = Int(display.frame.width * display.scale), height = Int(display.frame.height * display.scale)
            return Frame(display: display, picture: solidPicture(width, height, display.id == 1 ? 0xFFFF_0000 : 0xFF00_00FF))
        }
    }

    func capture(window: CGWindowID, options: CaptureOptions) async throws -> WindowShot {
        guard let windowShot else { throw CaptureError.windowGone }
        return windowShot
    }

    func windows() -> [WindowInfo] { [Self.window] }
}

nonisolated struct FailingEncoder: ImageEncoding {
    func encode(_ picture: Bitmap, light: BrightPicture?, job: EncodeJob) async throws -> Data { throw ExportError.encoder("none") }
    func convert(_ image: Data, job: EncodeJob) async throws -> Data { throw ExportError.encoder("none") }
}

/// Preferences that vanish with the test.
final class TemporaryPreferences {
    let preferences: Preferences
    private let suite = "screenshot-tests-" + UUID().uuidString

    init() { preferences = Preferences(suite: suite) }
    isolated deinit { UserDefaults.standard.removePersistentDomain(forName: suite) }
}

nonisolated final class TemporaryFolder: Sendable {
    let url = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString, directoryHint: .isDirectory)
    init() { try? FileManager.default.createDirectory(at: url, withIntermediateDirectories: true) }
    deinit { try? FileManager.default.removeItem(at: url) }
}
