import Foundation
import ScreenshotKit

/// Preferences that vanish with the test.
final class TemporaryPreferences {
    let store: Preferences
    private let suite = "screenshot-kit-tests-" + UUID().uuidString

    init() { store = Preferences(suite: suite) }
    deinit { UserDefaults.standard.removePersistentDomain(forName: suite) }
}
