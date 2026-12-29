import Foundation
import ScreenshotKit
import Testing
@testable import StudioUI

@Suite struct UpdateModelTests {
    private let temporary = TemporaryPreferences()
    private let release = ReleaseInfo.sample("2.0.0")

    private func makeModel(_ service: ScriptedUpdates) -> UpdateModel {
        UpdateModel(preferences: temporary.model, service: service, currentVersion: "1.0.0")
    }

    private func offer(_ release: ReleaseInfo) throws {
        temporary.model[Key.availableUpdate] = String(decoding: try JSONEncoder().encode(release), as: UTF8.self)
    }

    @Test func startsIdle() {
        let model = makeModel(ScriptedUpdates())
        #expect(model.phase == .idle)
        #expect(model.lastCheck == nil)
    }

    @Test func aCheckMayFindNothing() async throws {
        try offer(.sample("1.5.0"))
        let model = makeModel(ScriptedUpdates(checks: [.checking, .upToDate]))
        model.check()
        #expect(model.phase == .checking)
        #expect(await eventually { model.phase == .upToDate })
        #expect(temporary.store[Key.availableUpdate].isEmpty)
        #expect(model.lastCheck != nil)
    }

    @Test func aCheckMayFindARelease() async {
        let model = makeModel(ScriptedUpdates(checks: [.checking, .available(release)]))
        model.check()
        #expect(await eventually { model.phase == .available(release) })
        let other = makeModel(ScriptedUpdates())
        #expect(other.phase == .available(release))
    }

    @Test func aCheckMayFail() async {
        let model = makeModel(ScriptedUpdates(checks: [.checking, .failed(.offline, detail: "URLError -1009")]))
        model.check()
        #expect(await eventually { model.phase == .failed(.offline, detail: "URLError -1009", release: nil) })
        #expect(model.lastCheck == nil)
        #expect(model.details?.contains("offline: URLError -1009") == true)
    }

    @Test func anUpdaterThatDiesIsAFailure() async {
        let model = makeModel(ScriptedUpdates(checks: [.checking]))
        model.check()
        #expect(await eventually { if case .failed(.unknown, _, nil) = model.phase { true } else { false } })
    }

    @Test func offersWhatTheResidentAppFound() throws {
        let model = makeModel(ScriptedUpdates())
        try offer(release)
        #expect(model.phase == .available(release))
        try offer(.sample("1.0.0"))
        #expect(model.phase == .idle)
        temporary.model[Key.availableUpdate] = "{ nonsense"
        #expect(model.phase == .idle)
    }

    @Test func aFindAfterACheckReplacesUpToDate() async throws {
        let model = makeModel(ScriptedUpdates(checks: [.upToDate]))
        model.check()
        #expect(await eventually { model.phase == .upToDate })
        try offer(release)
        #expect(model.phase == .available(release))
    }

    @Test func installsStepByStep() async throws {
        try offer(release)
        let events: [UpdateEvent] = [.downloading(fraction: 0.4)]
        let model = makeModel(ScriptedUpdates(installation: events, staysAtWork: true))
        model.install()
        #expect(model.phase == .downloading(release, fraction: 0))
        #expect(await eventually { model.phase == .downloading(release, fraction: 0.4) })
        #expect(model.canBeInterrupted)
        model.cancel()
    }

    @Test(arguments: [(UpdateEvent.verifying, true), (.installing, false), (.relaunching, false)])
    func laterStepsCannotBeInterrupted(event: UpdateEvent, canBeInterrupted: Bool) async throws {
        try offer(release)
        let model = makeModel(ScriptedUpdates(installation: [.downloading(fraction: 1), event], staysAtWork: true))
        model.install()
        #expect(await eventually { model.phase.release == release && !isDownloading(model.phase) })
        #expect(model.canBeInterrupted == canBeInterrupted)
        model.cancel()
        #expect(model.phase.isBusy == !canBeInterrupted)
    }

    private func isDownloading(_ phase: UpdatePhase) -> Bool {
        if case .downloading = phase { true } else { false }
    }

    @Test func progressStaysInRange() async throws {
        try offer(release)
        let model = makeModel(ScriptedUpdates(installation: [.downloading(fraction: 7)], staysAtWork: true))
        model.install()
        #expect(await eventually { model.phase == .downloading(release, fraction: 1) })
        model.cancel()
    }

    @Test func aFailedInstallationCanBeTriedAgain() async throws {
        try offer(release)
        let model = makeModel(ScriptedUpdates(installation: [.failed(.diskSpace, detail: "full")]))
        model.install()
        #expect(await eventually { model.phase == .failed(.diskSpace, detail: "full", release: release) })
        model.retry()
        #expect(model.phase == .downloading(release, fraction: 0))
    }

    @Test func cancellingEndsTheUpdaterAndKeepsTheOffer() async throws {
        try offer(release)
        let service = ScriptedUpdates(installation: [.downloading(fraction: 0.1)], staysAtWork: true)
        let model = makeModel(service)
        model.install()
        #expect(await eventually { model.phase == .downloading(release, fraction: 0.1) })
        model.cancel()
        #expect(model.phase == .available(release))
        #expect(await eventually { service.interruptionCount == 1 })
    }

    @Test func aSkippedVersionIsOnlyOfferedWhenAskedFor() async throws {
        try offer(release)
        let model = makeModel(ScriptedUpdates(checks: [.available(release)]))
        model.skip()
        #expect(temporary.store[Key.skippedVersion] == "2.0.0")
        #expect(model.phase == .idle)
        model.check()
        #expect(await eventually { model.phase == .available(release) })
    }

    @Test func theWindowForgetsOldFailures() async throws {
        let model = makeModel(ScriptedUpdates(checks: [.failed(.server, detail: "HTTP 500")], staysAtWork: true))
        model.prepareForWindow()
        #expect(await eventually { model.phase == .failed(.server, detail: "HTTP 500", release: nil) })
        try offer(release)
        model.prepareForWindow()
        #expect(model.phase == .available(release))
    }

    @Test(arguments: [
        ("https://github.com/zoefix/screenshot/releases/tag/v2.0.0", true),
        ("http://github.com/zoefix/screenshot/releases/tag/v2.0.0", false),
        ("https://github.com/someone/else/releases", false),
        ("https://github.com.example.com/zoefix/screenshot/releases", false),
    ])
    func opensOnlyPagesOfTheProject(page: String, isTrusted: Bool) throws {
        try offer(.sample("2.0.0", page: page))
        let address = makeModel(ScriptedUpdates()).downloadPage.absoluteString
        #expect(address == (isTrusted ? page : "https://github.com/zoefix/screenshot/releases/latest"))
    }
}
