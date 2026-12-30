import ScreenshotKit

/// Why a page has stopped turning by itself.
nonisolated enum ScrollEnding: String, CaseIterable, Sendable {
    /// Nothing more comes.
    case end
    /// It has not moved at all.
    case stuck
    /// It has not moved, because macOS does not let this app turn the wheel there.
    case denied
    /// The image cannot get any longer.
    case full
    /// The pictures do not fit together any more, not even after going back.
    case lost
    /// Something else is in front of the page.
    case covered
    /// The user has pressed the button, or has taken over.
    case paused

    /// What has happened, and what to do now.
    var text: String {
        switch self {
        case .full: L("scroll.full")
        case .denied: L("scroll.auto.denied", SystemSettings.controlName)
        case .end, .stuck, .lost, .covered, .paused: L("scroll.stopped.\(rawValue)")
        }
    }

    var isWarning: Bool { self != .end && self != .paused }
}
