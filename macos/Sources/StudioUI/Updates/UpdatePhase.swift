import ScreenshotKit

/// How far looking for an update or installing one has come.
nonisolated enum UpdatePhase: Equatable, Sendable {
    case idle
    case checking
    case upToDate
    case available(ReleaseInfo)
    case downloading(ReleaseInfo, fraction: Double)
    case verifying(ReleaseInfo)
    case installing(ReleaseInfo)
    case relaunching(ReleaseInfo)
    /// Without a release it was the check that failed.
    case failed(UpdateFailure, detail: String, release: ReleaseInfo?)

    var release: ReleaseInfo? {
        switch self {
        case .available(let release), .downloading(let release, _), .verifying(let release), .installing(let release),
             .relaunching(let release): release
        case .failed(_, _, let release): release
        case .idle, .checking, .upToDate: nil
        }
    }

    /// The updater is at work.
    var isBusy: Bool {
        switch self {
        case .checking, .downloading, .verifying, .installing, .relaunching: true
        case .idle, .upToDate, .available, .failed: false
        }
    }

    /// The installed app is being replaced, which nobody may interrupt.
    var isReplacing: Bool {
        switch self {
        case .installing, .relaunching: true
        default: false
        }
    }

    var isRelaunching: Bool {
        if case .relaunching = self { true } else { false }
    }

    /// The same for all steps of an installation, so the window is not laid out again for each of them.
    var stage: Int {
        switch self {
        case .idle: 0
        case .checking: 1
        case .upToDate: 2
        case .available: 3
        case .downloading, .verifying, .installing, .relaunching: 4
        case .failed: 5
        }
    }
}
