import Foundation
import Observation
import ScreenshotKit

/// Where updates come from: the updater process, or a stand-in for tests.
nonisolated protocol UpdateService: Sendable {
    func check() -> AsyncStream<UpdateEvent>
    func install(_ release: ReleaseInfo) -> AsyncStream<UpdateEvent>
}

extension UpdaterClient: UpdateService {}

/// The state of updates, shared by the About pane and the update window.
@Observable
final class UpdateModel {
    let currentVersion: String

    @ObservationIgnored private let preferences: PreferenceModel
    @ObservationIgnored private let service: any UpdateService
    @ObservationIgnored private var work: Task<Void, Never>?
    /// What this process has found out or is doing, nil before it did anything.
    private var activity: UpdatePhase?

    init(preferences: PreferenceModel, service: any UpdateService, currentVersion: String = AppIdentity.version) {
        self.preferences = preferences
        self.service = service
        self.currentVersion = currentVersion
    }

    var phase: UpdatePhase {
        switch activity {
        // The resident app may find an update at any time.
        case nil, .upToDate: offered.map(UpdatePhase.available) ?? activity ?? .idle
        case let activity?: activity
        }
    }

    var canBeInterrupted: Bool { !phase.isReplacing }

    var lastCheck: Date? {
        let seconds = preferences[Key.lastUpdateCheck]
        return seconds > 0 ? Date(timeIntervalSince1970: seconds) : nil
    }

    func check() {
        guard !phase.isBusy else { return }
        activity = .checking
        follow(service.check(), installing: nil)
    }

    /// The update window opens, perhaps from an old notification. It needs something to show, but not an old failure.
    func prepareForWindow() {
        if case .failed = activity { activity = nil }
        if phase.release == nil { check() }
    }

    func install() {
        guard !phase.isBusy, let release = phase.release else { return }
        activity = .downloading(release, fraction: 0)
        follow(service.install(release), installing: release)
    }

    func retry() {
        if phase.release == nil { check() } else { install() }
    }

    /// Automatic checks do not offer this version again. Looking for updates by hand still does.
    func skip() {
        guard !phase.isBusy, let release = phase.release else { return }
        preferences[Key.skippedVersion] = release.version
        activity = nil
    }

    /// Ends the updater unless it is already replacing the app.
    func cancel() {
        guard phase.isBusy, canBeInterrupted else { return }
        let release = phase.release
        work?.cancel()
        work = nil
        activity = release.map(UpdatePhase.available)
    }

    private func follow(_ events: AsyncStream<UpdateEvent>, installing release: ReleaseInfo?) {
        work = Task {
            for await event in events {
                guard !Task.isCancelled else { return }
                receive(event, installing: release)
                if !phase.isBusy { tell() }
            }
            guard !Task.isCancelled, phase.isBusy, !phase.isRelaunching else { return }
            activity = .failed(.unknown, detail: "The updater ended without a result", release: release)
            tell()
        }
    }

    /// How it has ended. Two windows may show it, so it is said here.
    private func tell() { Announcement.say([headline, explanation].compactMap(\.self).joined(separator: " ")) }

    private func receive(_ event: UpdateEvent, installing release: ReleaseInfo?) {
        switch event {
        case .checking: break
        case .upToDate:
            remember(nil)
            activity = .upToDate
        case .available(let found):
            remember(found)
            activity = .available(found)
        case .downloading(let fraction):
            if let release { activity = .downloading(release, fraction: fraction.clamped(to: 0...1)) }
        case .verifying: activity = release.map(UpdatePhase.verifying) ?? activity
        case .installing: activity = release.map(UpdatePhase.installing) ?? activity
        case .relaunching: activity = release.map(UpdatePhase.relaunching) ?? activity
        case .failed(let failure, let detail): activity = .failed(failure, detail: detail, release: release)
        }
    }

    /// The menu of the resident app shows what was found here, too.
    private func remember(_ release: ReleaseInfo?) {
        preferences[Key.lastUpdateCheck] = Date().timeIntervalSince1970
        let data = release.flatMap { try? JSONEncoder().encode($0) }
        preferences[Key.availableUpdate] = data.map { String(decoding: $0, as: UTF8.self) } ?? ""
    }

    /// What the resident app found, unless it is installed by now or the user does not want it.
    private var offered: ReleaseInfo? {
        let text = preferences[Key.availableUpdate]
        guard !text.isEmpty,
              let release = try? JSONDecoder().decode(ReleaseInfo.self, from: Data(text.utf8)) else { return nil }
        return [currentVersion, preferences[Key.skippedVersion]].contains(release.version) ? nil : release
    }
}

extension UpdateModel {
    /// Where to download the release by hand. What the server said is only used when it leads to this project.
    var downloadPage: URL {
        let latest = AppIdentity.repositoryURL.appending(path: "releases/latest")
        guard let page = phase.release?.page, page.scheme == "https", page.host() == AppIdentity.repositoryURL.host(),
              page.path().hasPrefix(AppIdentity.repositoryURL.path() + "/") else { return latest }
        return page
    }

    /// For a report about something that went wrong.
    var details: String? {
        guard case .failed(let failure, let detail, let release) = phase else { return nil }
        let versions = [currentVersion, release?.version].compactMap { $0 }.joined(separator: " → ")
        return """
            \(AppIdentity.name) \(versions)
            macOS \(ProcessInfo.processInfo.operatingSystemVersionString)
            \(failure.rawValue): \(detail)
            """
    }
}
