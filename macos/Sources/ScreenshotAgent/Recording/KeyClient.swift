import Foundation
import ScreenshotKit

/// The keys that are pressed, from the recorder service: only what a recording shows of them, and only while this is open.
final class KeyClient {
    var onStroke: ((KeyStroke) -> Void)?

    private var connection: ServiceConnection<any RecorderProtocol>?

    /// Returns whether the user allows it.
    func watch(_ shown: ShownKeys) async -> Bool {
        let connection = connection ?? .recorder({ [weak self] event in
            Task { @MainActor [weak self] in
                if case .key(let stroke) = event { self?.onStroke?(stroke) }
            }
        })
        self.connection = connection
        let isAllowed = try? await connection.call { (service, answer: SingleAnswer<Bool>) in
            service.watch(keys: shown.rawValue) { answer.succeed($0) }
        }
        return isAllowed ?? false
    }

    func close() {
        connection?.close()
        connection = nil
    }
}
