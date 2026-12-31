import Foundation
import ScreenshotKit

/// What the user allows the recorder service, and what it finds on this Mac. Every question has a connection of its own, so
/// the service ends right after the answer unless somebody else needs it.
enum RecorderAccess {
    /// Nobody is asked for these answers, so they come at once. In seconds.
    private static let patience = 20.0

    /// Asks the user when that has not happened yet, and publishes the answer.
    static func requestMicrophone(_ preferences: Preferences) async -> Bool {
        let isGranted = await ask { service, answer in service.requestMicrophone { answer.succeed($0) } }
        preferences[Key.microphonePermission] = isGranted ? .granted : .denied
        return isGranted
    }

    static func requestCamera(_ preferences: Preferences) async -> Bool {
        let isGranted = await ask { service, answer in service.requestCamera { answer.succeed($0) } }
        preferences[Key.cameraPermission] = isGranted ? .granted : .denied
        return isGranted
    }

    static func requestKeys(_ preferences: Preferences) async -> Bool {
        let isGranted = await ask { service, answer in service.requestKeys { answer.succeed($0) } }
        preferences[Key.keysPermission] = isGranted ? .granted : .denied
        return isGranted
    }

    private static func ask(_ question: (any RecorderProtocol, SingleAnswer<Bool>) -> Void) async -> Bool {
        let connection = ServiceConnection.recorder()
        defer { connection.close() }
        return (try? await connection.call(question)) ?? false
    }

    /// Publishes what the user has allowed or taken back in System Settings meanwhile.
    static func refresh(_ preferences: Preferences) async {
        let connection = ServiceConnection.recorder()
        defer { connection.close() }
        let answer = try? await connection.call(within: patience) { (service, answer: SingleAnswer<Data>) in
            service.permissions { answer.reply($0, nil) }
        }
        guard let answer, let found = try? JSONDecoder().decode(RecorderPermissions.self, from: answer) else { return }
        preferences[Key.microphonePermission] = found.microphone
        preferences[Key.cameraPermission] = found.camera
        // The system does not tell a no from a question that was never asked, but this app remembers whether it has asked.
        let hasAsked = preferences[Key.keysPermission] != .unknown
        preferences[Key.keysPermission] = found.keys == .granted ? .granted : hasAsked ? .denied : .unknown
    }

    static func devices() async -> CaptureDevices? {
        let connection = ServiceConnection.recorder()
        defer { connection.close() }
        let answer = try? await connection.call(within: patience) { (service, answer: SingleAnswer<Data>) in
            service.devices { answer.reply($0, nil) }
        }
        return answer.flatMap { try? JSONDecoder().decode(CaptureDevices.self, from: $0) }
    }
}

/// The cameras and microphones, as of the last look. This app never loads what it takes to look by itself.
final class CaptureDeviceList {
    private(set) var devices: CaptureDevices
    private var search: Task<Void, Never>?
    private let look: @MainActor () async -> CaptureDevices?

    init(_ devices: CaptureDevices = CaptureDevices(), look: @escaping @MainActor () async -> CaptureDevices? = { await RecorderAccess.devices() }) {
        self.devices = devices
        self.look = look
    }

    /// Something may have been plugged in since the last time.
    func refresh() {
        guard search == nil else { return }
        search = Task {
            if let found = await look() { devices = found }
            search = nil
        }
    }
}
