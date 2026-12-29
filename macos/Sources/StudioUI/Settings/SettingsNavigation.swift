import Observation
import ScreenshotKit

/// Which pane the settings show and what the user is looking for.
@Observable
final class SettingsNavigation {
    var pane = SettingsPane.general
    var query = ""
    /// Goes up each time the search field should get the keyboard.
    private(set) var searchRequests = 0

    /// Someone asked for a certain pane, so an old search must not hide it.
    func show(_ pane: SettingsPane) {
        query = ""
        self.pane = pane
    }

    func startSearching() { searchRequests += 1 }
}
