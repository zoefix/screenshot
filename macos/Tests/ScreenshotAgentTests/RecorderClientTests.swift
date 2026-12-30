import CoreGraphics
import Foundation
import ScreenshotKit
import Testing
@testable import ScreenshotAgent

/// The recorder service exists only inside of the app. Whoever asks for it here gets an error instead of waiting forever.
@MainActor @Suite(.timeLimit(.minutes(1))) struct RecorderClientTests {
    private let job = RecordJob(source: .display(1), width: 320, height: 200, folder: Data())

    @Test func aRecordingWithoutTheServiceDoesNotBegin() async {
        let client = RecorderClient()
        client.prepare(job)
        await #expect(throws: (any Error).self) { try await client.start(job) }
        await #expect(throws: (any Error).self, "it is over") { try await client.start(job) }
        await #expect(throws: (any Error).self) { _ = try await client.stop() }
        await client.discard()
    }

    @Test func gettingReadyTellsWhatIsWrong() async {
        let client = RecorderClient()
        let (failures, continuation) = AsyncStream.makeStream(of: String.self)
        client.onFailure = { continuation.yield(String(describing: $0)) }
        client.prepare(job)
        var failure: String?
        for await found in failures {
            failure = found
            break
        }
        #expect(failure?.isEmpty == false)
        client.close()
    }

    @Test func aReplayWithoutTheServiceDoesNotBegin() async {
        let client = ReplayClient()
        await #expect(throws: (any Error).self) { try await client.start(ReplayJob(recording: job, seconds: 15)) }
        client.close()
        await #expect(throws: (any Error).self) { _ = try await client.save(in: Data()) }
    }

    @Test func nobodyKnowsAnythingWithoutTheService() async {
        let store = TemporaryPreferences(), devices = await RecorderAccess.devices()
        #expect(devices == nil)
        await RecorderAccess.refresh(store.preferences)
        #expect(store.preferences[Key.cameraPermission] == .unknown, "no answer is not a no")
        let isAllowed = await RecorderAccess.requestCamera(store.preferences)
        #expect(!isAllowed && store.preferences[Key.cameraPermission] == .denied)
    }
}
