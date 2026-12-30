import Foundation
import IOSurface
import ScreenshotKit

/// What a camera sees, from the recorder service. The camera is on for exactly as long as this one is open.
final class CameraClient {
    /// Nil when there is no picture any more: the camera was unplugged, or it does not work.
    var onPicture: ((IOSurface?) -> Void)?

    private var connection: ServiceConnection<any RecorderProtocol>?
    private var camera = ""
    /// How often the service was lost since the last picture.
    private var losses = 0

    /// An empty identifier stands for the camera the system prefers. Takes the place of the one before.
    func watch(_ camera: String) {
        self.camera = camera
        let connection = connection ?? .recorder(
            { [weak self] event in Task { @MainActor [weak self] in self?.receive(event) } },
            onLost: { [weak self] in Task { @MainActor [weak self] in self?.lost() } })
        self.connection = connection
        Task { await connection.tell { $0.watch(camera: camera) } }
    }

    func close() {
        connection?.close()
        connection = nil
    }

    private func receive(_ event: RecorderEvent) {
        switch event {
        case .picture(let picture, let taken):
            losses = 0
            onPicture?(picture)
            // The next one comes now, and until then this one belongs to the window.
            taken()
        case .cameraLost: onPicture?(nil)
        case .progress, .ended, .key, .replayEnded: break
        }
    }

    /// The service came to a sudden end. It starts again with the next question.
    private func lost() {
        onPicture?(nil)
        losses += 1
        guard losses < 4 else { return }
        Task {
            try? await Task.sleep(for: .seconds(1))
            if connection != nil { watch(camera) }
        }
    }
}
