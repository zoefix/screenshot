import AppKit
import ScreenshotKit
import UserNotifications

/// Looks for updates now and then, in a helper process that ends right after.
final class UpdateWatcher: NSObject, UNUserNotificationCenterDelegate {
    private static let interval: TimeInterval = 6 * 3600
    private static let announced = PreferenceKey("updates.announced", "")

    private let preferences: Preferences
    private var timer: Timer?
    private var check: Task<Void, Never>?

    init(preferences: Preferences) {
        self.preferences = preferences
        super.init()
    }

    var available: ReleaseInfo? {
        let text = preferences[Key.availableUpdate]
        guard !text.isEmpty, let release = try? JSONDecoder().decode(ReleaseInfo.self, from: Data(text.utf8)) else { return nil }
        return release.version == AppIdentity.version || release.version == preferences[Key.skippedVersion] ? nil : release
    }

    func reschedule() {
        timer?.invalidate()
        timer = nil
        guard preferences[Key.checkForUpdates], !AppIdentity.isDevelopmentBuild else { return }
        let elapsed = Date().timeIntervalSince1970 - preferences[Key.lastUpdateCheck]
        let wait = elapsed < 0 || elapsed >= Self.interval ? 30 : max(30, Self.interval - elapsed)
        let timer = Timer(timeInterval: wait, repeats: false) { [weak self] _ in MainActor.assumeIsolated { self?.look() } }
        timer.tolerance = wait * 0.1
        RunLoop.main.add(timer, forMode: .common)
        self.timer = timer
    }

    private func look() {
        guard check == nil else { return }
        check = Task {
            for await event in UpdaterClient().check() {
                switch event {
                case .available(let release): offer(release)
                case .upToDate: preferences[Key.availableUpdate] = ""
                case .failed(let reason, _): Log.updates.notice("Update check failed: \(reason.rawValue, privacy: .public)")
                default: break
                }
            }
            preferences[Key.lastUpdateCheck] = Date().timeIntervalSince1970
            check = nil
            reschedule()
        }
    }

    private func offer(_ release: ReleaseInfo) {
        guard let data = try? JSONEncoder().encode(release) else { return }
        preferences[Key.availableUpdate] = String(decoding: data, as: UTF8.self)
        guard release.version != preferences[Key.skippedVersion], release.version != preferences[Self.announced] else { return }
        preferences[Self.announced] = release.version
        notify(title: L("update.available.title", release.version), body: L("update.available.body"))
    }

    /// Says once that the update worked.
    func announceInstalled() {
        let version = preferences[Key.installedUpdate]
        guard !version.isEmpty else { return }
        preferences[Key.installedUpdate] = ""
        if version == AppIdentity.version { Toast.show(L("update.done", version), symbol: "checkmark.circle", seconds: 4) }
    }

    private func notify(title: String, body: String) {
        let center = UNUserNotificationCenter.current()
        center.delegate = self
        Task {
            guard (try? await center.requestAuthorization(options: [.alert])) == true else { return }
            let content = UNMutableNotificationContent()
            content.title = title
            content.body = body
            try? await center.add(UNNotificationRequest(identifier: "update", content: content, trigger: nil))
        }
    }

    nonisolated func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse) async {
        await MainActor.run { StudioLink.show(.update) }
    }

    nonisolated func userNotificationCenter(
        _ center: UNUserNotificationCenter, willPresent notification: UNNotification
    ) async -> UNNotificationPresentationOptions { [.banner] }
}
