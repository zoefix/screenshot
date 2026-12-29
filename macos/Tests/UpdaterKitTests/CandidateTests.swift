import Foundation
import ScreenshotKit
import Testing
@testable import UpdaterKit

@Suite struct CandidateTests {
    private let folder: TemporaryFolder

    init() throws { folder = try TemporaryFolder() }

    /// Why `app` may not replace version 1.0.0, or `nil` when it may.
    private func objection(to app: URL, version: String = "2.0.0", signedBy signer: Signer = .local) async -> UpdateFailure? {
        do {
            try await Candidate(app: app).check(isVersion: version, newerThan: "1.0.0", signedBy: signer)
            return nil
        } catch {
            return (error as? UpdateError)?.failure ?? .unknown
        }
    }

    private func sign(_ app: URL) async throws {
        let status = try await run("/usr/bin/codesign", "--force", "--sign", "-", app.path)
        #expect(status == 0)
    }

    @Test func acceptsASignedNewerApp() async throws {
        let app = try folder.makeApp(version: "2.0.0")
        try await sign(app)
        #expect(await objection(to: app) == nil)
    }

    @Test func refusesAnAppThatChangedAfterSigning() async throws {
        let app = try folder.makeApp(version: "2.0.0")
        try await sign(app)
        try folder.write(Data("{ }".utf8), to: "app/Screenshot.app/Contents/Resources/texts.json")
        #expect(await objection(to: app) == .signature)
    }

    @Test func refusesAFileAddedAfterSigning() async throws {
        let app = try folder.makeApp(version: "2.0.0")
        try await sign(app)
        try folder.write(Data(), to: "app/Screenshot.app/Contents/Resources/extra")
        #expect(await objection(to: app) == .signature)
    }

    @Test func refusesUnsignedAndForeignApps() async throws {
        let app = try folder.makeApp(version: "2.0.0")
        #expect(await objection(to: app) == .signature)
        try await sign(app)
        #expect(await objection(to: app, signedBy: .developer(team: "ABCDE12345")) == .signature)
    }

    @Test func refusesOtherApps() async throws {
        let app = try folder.makeApp(identifier: "com.apple.screenshot.launcher", version: "2.0.0")
        #expect(await objection(to: app) == .archive)
        #expect(await objection(to: folder.url.appending(path: "missing/Screenshot.app")) == .archive)
    }

    @Test func refusesVersionsOtherThanTheAnnouncedOne() async throws {
        let app = try folder.makeApp(version: "2.0.1")
        #expect(await objection(to: app) == .version)
    }

    @Test(arguments: ["1.0.0", "0.9.0", "nonsense"]) func refusesVersionsThatAreNotNewer(version: String) async throws {
        let app = try folder.makeApp(version: version)
        #expect(await objection(to: app, version: version) == .version)
    }

    @Test(arguments: ["99.0", "26.x", ""]) func refusesVersionsForLaterSystems(system: String) async throws {
        let app = try folder.makeApp(version: "2.0.0", minimumSystem: system)
        #expect(await objection(to: app) == .version)
    }

    @Test(arguments: ["/etc/hosts", "../../../../outside", "Contents/../../outside"])
    func refusesLinksThatLeaveTheApp(target: String) async throws {
        let app = try folder.makeApp(version: "2.0.0")
        try FileManager.default.createSymbolicLink(
            atPath: app.appending(path: "Contents/Resources/link").path, withDestinationPath: target)
        #expect(await objection(to: app) == .archive)
    }

    @Test func refusesALinkInPlaceOfTheApp() async throws {
        let app = try folder.makeApp(version: "2.0.0"), link = folder.url.appending(path: "Screenshot.app")
        try FileManager.default.createSymbolicLink(at: link, withDestinationURL: app)
        #expect(await objection(to: link) == .archive)
    }
}

@Suite struct SignerTests {
    @Test func pinsTheTeamAndTheKindOfCertificate() {
        let requirement = Signer.developer(team: "ABCDE12345").requirement
        #expect(requirement.contains("identifier \"io.github.zoefix.screenshot\""))
        #expect(requirement.contains("anchor apple generic"))
        #expect(requirement.contains("certificate 1[field.1.2.840.113635.100.6.2.6]"))
        #expect(requirement.contains("certificate leaf[field.1.2.840.113635.100.6.1.13]"))
        #expect(requirement.contains("certificate leaf[subject.OU] = \"ABCDE12345\""))
        #expect(!requirement.contains("\n"))
    }

    @Test func refusesTheSystemsOwnPrograms() async {
        for signer in [Signer.local, .developer(team: "ABCDE12345")] {
            await #expect(throws: UpdateError.self) { try await signer.check(URL(filePath: "/usr/bin/true")) }
        }
    }

    /// Each check waits for work on other threads. Were they to share the threads of all tasks, as many of them as there
    /// are processors would wait forever.
    @Test(.timeLimit(.minutes(1))) func manyChecksAtOnceDoNotBlockEachOther() async throws {
        let folder = try TemporaryFolder(), app = try folder.makeApp(version: "2.0.0")
        #expect(try await run("/usr/bin/codesign", "--force", "--sign", "-", app.path) == 0)
        try await withThrowingTaskGroup(of: Void.self) { group in
            for _ in 0..<ProcessInfo.processInfo.activeProcessorCount * 2 { group.addTask { try await Signer.local.check(app) } }
            try await group.waitForAll()
        }
    }

    @Test func localBuildsTakeUpdatesOnlyFromThisMac() throws {
        let internet = try UpdateSource(environment: [:])
        let here = try UpdateSource(environment: [UpdateSource.overrideVariable: "http://127.0.0.1:8000/latest"])
        #expect(throws: UpdateError.self) { try Signer.local.check(internet) }
        try Signer.local.check(here)
        try Signer.developer(team: "ABCDE12345").check(internet)
        try Signer.developer(team: "ABCDE12345").check(here)
    }
}
