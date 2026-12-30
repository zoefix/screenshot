import Foundation

/// What other programs may ask of the app, written as an address such as `screenshot://capture/area?delay=3`. Any web page can open one, so
/// there are only these few: no path, no text and no key has a place in them.
public enum OutsideCommand: Hashable, Sendable {
    public enum Capture: String, CaseIterable, Sendable {
        case area, window, screen
        /// The same area as the last time.
        case last
        /// The text in an area, and that text in the language of the user.
        case text, translation
    }

    /// What to do with the image on the clipboard.
    public enum Clipboard: String, CaseIterable, Sendable { case edit, pin, text, translation }

    /// Begins after some seconds, 60 at most, or at once with 0.
    case capture(Capture, delay: Int)
    /// Lets the user select what to record. The recording itself only begins with its own button.
    case selectRecording
    case stopRecording
    /// Keeps the last seconds, if the replay is on.
    case saveReplay
    case clipboard(Clipboard)
    case history
    case settings

    private static let scheme = "screenshot://", delay = "?delay="
    private static let delays = 1...60
    /// Of an address, far more than any of these has.
    private static let longest = 120

    /// Nil for everything that is not, letter by letter, what `url` gives for one of the commands.
    public init?(_ url: URL) {
        let address = url.absoluteString
        guard address.utf8.count <= Self.longest else { return nil }
        let seconds = address.split(separator: "=").last.flatMap { Int($0) } ?? 0
        guard let command = Self.all(delay: Self.delays.contains(seconds) ? seconds : 0).first(where: { $0.address == address }) else { return nil }
        self = command
    }

    public var url: URL { URL(string: address)! }

    private var address: String {
        switch self {
        case .capture(let capture, let seconds):
            Self.scheme + "capture/" + capture.rawValue + (seconds > 0 ? Self.delay + String(min(seconds, Self.delays.upperBound)) : "")
        case .selectRecording: Self.scheme + "capture/recording"
        case .stopRecording: Self.scheme + "recording/stop"
        case .saveReplay: Self.scheme + "replay/save"
        case .clipboard(let use): Self.scheme + "clipboard/" + use.rawValue
        case .history: Self.scheme + "history"
        case .settings: Self.scheme + "settings"
        }
    }

    private static func all(delay: Int) -> [OutsideCommand] {
        let captures: [OutsideCommand] = Capture.allCases.map { .capture($0, delay: delay) }
        let uses: [OutsideCommand] = Clipboard.allCases.map { .clipboard($0) }
        return captures + uses + [.selectRecording, .stopRecording, .saveReplay, .history, .settings]
    }
}
