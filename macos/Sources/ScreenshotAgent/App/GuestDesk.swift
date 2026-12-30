import AppKit
import ScreenshotKit

/// Does what other programs ask for with an address. Nothing is recorded, and nothing leaves this Mac, before the user has done something in a
/// window of this app.
final class GuestDesk {
    private let preferences: Preferences
    private let captures: CaptureController
    private let recorder: RecordController
    private let replay: ReplayController
    private let opener: ImageOpener
    private let show: @MainActor (StudioWindow) -> Void
    private let giveBack: @MainActor () async -> Void
    private let door: Doorkeeper

    /// `opener` is only for guests: their images must not get to a model by themselves. Checks bring other windows and another front.
    init(
        preferences: Preferences, captures: CaptureController, recorder: RecordController, replay: ReplayController, opener: ImageOpener,
        door: Doorkeeper = Doorkeeper(), show: @escaping @MainActor (StudioWindow) -> Void = { StudioLink.show($0) },
        giveBack: @escaping @MainActor () async -> Void = { await FrontApp.giveBack() }
    ) {
        self.preferences = preferences
        self.captures = captures
        self.recorder = recorder
        self.replay = replay
        self.opener = opener
        self.door = door
        self.show = show
        self.giveBack = giveBack
        door.isBusy = { [weak self] in self?.isOccupied ?? true }
        door.onCommand = { [weak self] in self?.serve($0) }
    }

    func receive(_ command: OutsideCommand) { door.receive(command) }

    /// The app is ready. Whoever was there before is turned away if the user has to be shown around first.
    func open(turningAway: Bool) { door.open(turningAway: turningAway) }

    /// The user is choosing something, or is being shown around.
    private var isOccupied: Bool {
        if !captures.isIdle || recorder.phase == .counting { return true }
        return !preferences[Key.onboardingDone]
            && !NSRunningApplication.runningApplications(withBundleIdentifier: AppIdentity.studioBundleID).isEmpty
    }

    private func serve(_ command: OutsideCommand) {
        Task {
            if !command.opensStudio { await giveBack() }
            // The user may have begun something meanwhile.
            if !isOccupied { perform(command) }
        }
    }

    private func perform(_ command: OutsideCommand) {
        switch command {
        case .capture(let capture, let delay): captures.start(capture.mode, after: delay)
        case .selectRecording: if recorder.phase == .idle { captures.start(.recording) }
        case .stopRecording: recorder.stop()
        case .saveReplay: replay.save()
        case .clipboard(let use): opener.openClipboard(for: use.purpose)
        case .history: show(.history)
        case .settings: show(.settings(.general))
        }
    }
}

private extension OutsideCommand {
    /// Its window comes to the front in any case.
    var opensStudio: Bool {
        switch self {
        case .history, .settings, .clipboard(.edit): true
        case .capture, .selectRecording, .stopRecording, .saveReplay, .clipboard: false
        }
    }
}

private extension OutsideCommand.Capture {
    var mode: CaptureController.Mode {
        switch self {
        case .area: .area
        case .window: .window
        case .screen: .screen
        case .last: .lastArea
        case .text: .text
        case .translation: .translation
        }
    }
}

private extension OutsideCommand.Clipboard {
    var purpose: ImageOpener.Purpose {
        switch self {
        case .edit: .edit
        case .pin: .pin
        case .text: .read
        case .translation: .translate
        }
    }
}
