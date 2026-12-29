import AppKit
import ScreenshotKit

/// Puts the resident app together.
public final class AgentDelegate: NSObject, NSApplicationDelegate {
    private let preferences = Preferences.shared
    private lazy var thumbnails = ThumbnailStack(preferences: preferences)
    private lazy var delivery = ImageDelivery(preferences: preferences, encoder: EncoderClient(), thumbnails: thumbnails)
    private let screens = SystemScreenSource()
    private lazy var captures = CaptureController(source: screens, preferences: preferences, delivery: delivery)
    private lazy var shortcuts = ShortcutCenter(preferences: preferences)
    private lazy var updates = UpdateWatcher(preferences: preferences)
    private var menu: StatusMenu?
    private var observations: [AnyObject] = []

    public func applicationDidFinishLaunching(_ notification: Notification) {
        thumbnails.delivery = delivery
        captures.onPermissionMissing = { [weak self] in self?.permissionMissing() }
        shortcuts.onPress = { [weak self] in self?.pressed($0) }
        menu = StatusMenu(preferences: preferences, captures: captures, updates: updates)
        observations = [
            preferences.observe { [weak self] in self?.changed($0) },
            AgentLink.observe { [weak self] in self?.perform($0) },
        ]
        if preferences[Key.replaceSystemShortcuts] { SystemShortcuts.borrow(preferences) }
        shortcuts.reload()
        LoginItem.publish(preferences)
        updates.announceInstalled()
        updates.reschedule()
        Task { await start() }
    }

    public func applicationWillTerminate(_ notification: Notification) {
        SystemShortcuts.giveBack(preferences)
    }

    /// Opening the app again while it runs: there is no window, so the settings are what the user is looking for.
    public func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows: Bool) -> Bool {
        StudioLink.show(preferences[Key.onboardingDone] ? .settings(.general) : .onboarding)
        return false
    }

    public func applicationDidChangeScreenParameters(_ notification: Notification) { prepare() }

    /// Asking without the permission would make the system ask the user.
    private func prepare() {
        guard ScreenPermission.isGranted else { return }
        Task { await screens.prepare() }
    }

    private func start() async {
        await Task.detached(priority: .utility) { RecentFiles().removeOld() }.value
        await ScreenPermission.refresh(preferences)
        prepare()
        if !preferences[Key.onboardingDone] || !preferences[Key.screenPermission] { StudioLink.show(.onboarding) }
    }

    private func pressed(_ slot: ShortcutCenter.Slot) {
        switch slot {
        case .capture, .systemArea: captures.start(.area)
        case .window: captures.start(.window)
        case .screen, .systemScreen: captures.start(.screen)
        case .lastArea: captures.start(.lastArea)
        case .delayed: captures.start(.area, after: preferences[Key.captureDelay])
        }
    }

    private func changed(_ name: String) {
        switch name {
        case Key.replaceSystemShortcuts.name:
            if preferences[Key.replaceSystemShortcuts] { SystemShortcuts.borrow(preferences) } else { SystemShortcuts.giveBack(preferences) }
            shortcuts.reload()
        case _ where name.hasPrefix("shortcut."): shortcuts.reload()
        case Key.launchAtLogin.name: LoginItem.apply(preferences)
        case Key.checkForUpdates.name: updates.reschedule()
        case Key.availableUpdate.name, Key.skippedVersion.name: menu?.refreshIcon()
        default: break
        }
    }

    private func perform(_ command: AgentCommand) {
        switch command {
        case .requestPermission: ScreenPermission.request()
        case .refreshPermission: Task { await ScreenPermission.refresh(preferences) }
        case .capture: captures.start(.area)
        case .suspendShortcuts: shortcuts.suspend()
        case .resumeShortcuts: shortcuts.resume()
        case .relaunch: Relauncher.relaunch()
        }
    }

    private func permissionMissing() {
        // Granted meanwhile, but only a new process may use it.
        Task {
            await ScreenPermission.refresh(preferences)
            if preferences[Key.screenPermission], !ScreenPermission.isGranted { return Relauncher.relaunch() }
            StudioLink.show(.onboarding)
        }
    }
}
