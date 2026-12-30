import CoreGraphics
import Foundation
import Testing
@testable import ScreenshotKit

/// What the processes tell each other about recordings arrives as it was sent.
@Suite struct RecordingMessagesTests {
    private func sent<Value: Codable>(_ value: Value) throws -> Value { try JSONDecoder().decode(Value.self, from: JSONEncoder().encode(value)) }

    @Test(arguments: [KeyStroke.shortcut(["⇧", "⌘", "P"]), .key("↩"), .text("中"), .held([])])
    func strokes(stroke: KeyStroke) throws {
        #expect(try sent(stroke) == stroke)
    }

    @Test func devicesAndPermissions() throws {
        let microphone = CaptureDevice(id: "2", name: "“Studio”")
        let devices = CaptureDevices(cameras: [CaptureDevice(id: "1", name: "FaceTime HD")], microphones: [microphone])
        let permissions = RecorderPermissions(microphone: .granted, camera: .denied, keys: .unknown)
        #expect(try sent(devices) == devices && sent(permissions) == permissions)
    }

    @Test func replays() throws {
        var recording = RecordJob(source: .display(7), width: 640, height: 400, capturesSystemSound: true, microphone: "", folder: Data())
        let job = ReplayJob(recording: recording, seconds: 30)
        #expect(try sent(job) == job && recording.sounds == [.system, .microphone])
        recording.capturesSystemSound = false
        recording.microphone = nil
        #expect(recording.sounds.isEmpty)
    }

    @Test(arguments: [AgentCommand.requestCamera, .requestKeys, .requestMicrophone, .refreshRecorderPermissions])
    func commands(command: AgentCommand) {
        #expect(AgentCommand(text: command.text) == command)
    }

    /// Preferences written by hand or by another version must not stand in the way.
    @Test func unknownChoicesAreIgnored() {
        #expect(ShownKeys.read("everything") == nil && CameraCorner.read("middle") == nil && CameraShape.read(3) == nil)
        #expect(ShownKeys.read("shortcuts") == .shortcuts)
    }
}
