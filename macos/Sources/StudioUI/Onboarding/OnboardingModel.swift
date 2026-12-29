import Observation
import ScreenshotKit

/// The first steps with the app. The resident app does the work, this only asks for it and watches what comes of it.
@Observable
final class OnboardingModel {
    nonisolated enum Step: Int, CaseIterable, Sendable { case permission, shortcuts, practice }

    /// How many seconds without the permission mean that the user needs help.
    private static let patience = 10

    private(set) var step = Step.permission
    /// The user pressed the button, so the system has asked and its settings are open.
    private(set) var hasAsked = false
    private var secondsWaited = 0
    private var hasSkippedPractice = false
    private var capturesBefore = 0

    @ObservationIgnored private let preferences: PreferenceModel
    @ObservationIgnored private let send: (AgentCommand) -> Void
    @ObservationIgnored private let openSettings: () -> Void
    private let needsManualAdd: Bool

    init(
        preferences: PreferenceModel, send: @escaping (AgentCommand) -> Void,
        needsManualAdd: Bool = SystemSettings.screenRecordingNeedsManualAdd,
        openSettings: @escaping () -> Void = { SystemSettings.openScreenRecording() }
    ) {
        self.preferences = preferences
        self.send = send
        self.needsManualAdd = needsManualAdd
        self.openSettings = openSettings
    }

    /// Called each time the window is asked for, also while it is open.
    func resume() {
        send(.refreshPermission)
        if !isAllowed {
            step = .permission
            hasSkippedPractice = false
        } else if step == .permission {
            leavePermission()
        }
    }

    // MARK: Permission

    var isAllowed: Bool { preferences[Key.screenPermission] }

    /// The app may be missing from the system's list, or something else went wrong.
    var showsHelp: Bool { !isAllowed && (needsManualAdd || isStuck) }

    /// Asked a while ago, and still nothing.
    var isStuck: Bool { !isAllowed && secondsWaited >= Self.patience }

    func askForPermission() {
        send(.requestPermission)
        openSettings()
        hasAsked = true
    }

    /// Once a second while the step is on screen.
    func look() {
        send(.refreshPermission)
        if hasAsked { secondsWaited += 1 }
    }

    /// The permission arrived while the user was watching. The resident app has to start again before it may use it.
    func permissionArrived() {
        guard step == .permission else { return }
        send(.relaunch)
    }

    /// For a permission the running app does not notice.
    func restartApp() { send(.relaunch) }

    // MARK: Steps

    func advance() {
        switch step {
        case .permission: leavePermission()
        case .shortcuts: startPractice()
        case .practice: hasSkippedPractice = true
        }
    }

    func goBack() {
        if let previous = Step(rawValue: step.rawValue - 1) { step = previous }
    }

    /// Who has been through all of this before only came back for the permission.
    private func leavePermission() {
        if preferences[Key.onboardingDone] {
            step = .practice
            hasSkippedPractice = true
        } else {
            step = .shortcuts
        }
    }

    // MARK: Practice

    private func startPractice() {
        capturesBefore = preferences[Key.practiceCaptures]
        step = .practice
    }

    var hasPractised: Bool { step == .practice && preferences[Key.practiceCaptures] > capturesBefore }

    var isDone: Bool { step == .practice && (hasSkippedPractice || hasPractised) }

    /// What to press for a first screenshot, nil when the user has set nothing.
    var practiceShortcut: HotKey? {
        if let shortcut = preferences[Key.captureShortcut] { return shortcut }
        return preferences[Key.replaceSystemShortcuts] ? ShortcutConflicts.systemArea : nil
    }

    func capture() { send(.capture) }

    func finish() { preferences[Key.onboardingDone] = true }
}
