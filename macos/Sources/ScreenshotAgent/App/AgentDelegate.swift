import AppKit
import Export
import ScreenshotKit

/// Puts the resident app together.
public final class AgentDelegate: NSObject, NSApplicationDelegate {
    private let preferences = Preferences.shared
    private lazy var thumbnails = ThumbnailStack(preferences: preferences)
    private lazy var delivery = ImageDelivery(preferences: preferences, encoder: EncoderClient(), thumbnails: thumbnails)
    private let screens = SystemScreenSource()
    private lazy var captures = CaptureController(source: screens, preferences: preferences, delivery: delivery)
    private lazy var scrolling = LongCapture(preferences: preferences, delivery: delivery)
    private let store = CaptureStore()
    private lazy var history = HistoryKeeper(preferences: preferences, store: store, reader: ReaderClient())
    private lazy var opener = ImageOpener(preferences: preferences, history: history)
    /// For the image on the clipboard when another program has asked for it.
    private lazy var guestOpener = ImageOpener(preferences: preferences, history: history)
    private lazy var reader = TextReader(preferences: preferences)
    private lazy var pins = PinBoard(reader: ReaderClient())
    private lazy var planner = HomePlanner(TranslationPlanner(preferences: preferences))
    private lazy var translations = TranslationRoutes(
        TranslationDesk(preferences: preferences, planner: planner, client: TranslatorClient()), delivery: delivery, history: history,
        store: store, pins: pins
    ) { [weak self] in self?.failed($0) }
    private lazy var service = TextService(opener)
    private lazy var movies = MovieDelivery(preferences: preferences, thumbnails: thumbnails)
    private lazy var recorder = RecordController(preferences: preferences, delivery: movies)
    private lazy var replay = ReplayController(preferences: preferences, delivery: movies)
    private lazy var guests = GuestDesk(preferences: preferences, captures: captures, recorder: recorder, replay: replay, opener: guestOpener)
    private lazy var shortcuts = ShortcutCenter(preferences: preferences)
    private lazy var updates = UpdateWatcher(preferences: preferences)
    private var menu: StatusMenu?
    private var observations: [AnyObject] = []

    public func applicationDidFinishLaunching(_ notification: Notification) {
        thumbnails.delivery = delivery
        captures.onPermissionMissing = { [weak self] in self?.permissionMissing() }
        captures.onOther = { [weak self] in self?.finish($0, $1) }
        captures.onText = { [weak self] in self?.reader.warmUp() }
        captures.onTranslation = { [preferences] isCancelled in
            if isCancelled { return AssistantRoom.shared.clear() }
            if let choice = TranslationPlanner(preferences: preferences).assistant { AssistantRoom.shared.prepare(choice) }
        }
        opener.onImage = { [weak self] in self?.take($1, for: $0) }
        guestOpener.onImage = { [weak self] purpose, image in self?.planner.atHome { self?.take(image, for: purpose) } }
        NSApp.servicesProvider = service
        pins.onDeliver = { [weak self] in self?.delivery.deliver($0, $1) }
        pins.onTranslate = { [weak self] in self?.translations.open($0) }
        pins.style = { [preferences] in preferences[Key.outputStyle] }
        shortcuts.onPress = { [weak self] in self?.pressed($0) }
        delivery.onCapture = { [weak self] content, order in
            guard let self else { return nil }
            return history.keep(
                content.original, marks: content.marks, style: order.style, kind: order.kind, appName: order.appName,
                bundleID: order.bundleID, apps: content.apps)
        }
        delivery.onLongCapture = { [weak self] png, preview, scale, order in
            guard let self else { return nil }
            return history.keep(
                longCapture: png, preview: preview, scale: scale, style: order.style, appName: order.appName, bundleID: order.bundleID,
                apps: order.apps)
        }
        recorder.onPermissionMissing = { [weak self] in self?.permissionMissing() }
        recorder.onChange = { [weak self] in self?.recordingChanged() }
        replay.onPermissionMissing = { [weak self] in self?.permissionMissing() }
        thumbnails.onCapture = { [weak self] in self?.perform($0, on: $1) }
        thumbnails.onGone = { [weak self] in self?.history.forget($0) }
        menu = StatusMenu(
            preferences: preferences, captures: captures, recorder: recorder, replay: replay, pins: pins, updates: updates, history: history,
            opener: opener)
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

    /// Images opened with this app in the Finder, and addresses opened by any other program.
    public func application(_ application: NSApplication, open urls: [URL]) {
        let urls = urls.prefix(10)
        for file in urls where file.isFileURL { opener.open(file) }
        if let command = urls.lazy.compactMap({ OutsideCommand($0) }).first { guests.receive(command) }
    }

    public func applicationDidChangeScreenParameters(_ notification: Notification) { prepare() }

    /// Asking without the permission would make the system ask the user.
    private func prepare() {
        guard ScreenPermission.isGranted else { return }
        Task { await screens.prepare() }
    }

    private func start() async {
        await Task.detached(priority: .utility) { RecentFiles().removeOld() }.value
        history.clean()
        if let workshop = MovieWorkshop(leftIn: preferences) {
            workshop.rescue(movies)
            workshop.close()
        }
        await ScreenPermission.refresh(preferences)
        prepare()
        replay.begin()
        let isReady = preferences[Key.onboardingDone] && preferences[Key.screenPermission]
        if !isReady { StudioLink.show(.onboarding) }
        guests.open(turningAway: !isReady)
        await prepareReading()
    }

    /// The first time after an installation or an update, also one of macOS, the system needs a minute or two to get its
    /// models ready. Better now, in the background, than when somebody waits for the text.
    private func prepareReading() async {
        let state = "\(AppIdentity.version), macOS \(ProcessInfo.processInfo.operatingSystemVersionString)"
        guard preferences[Key.readyToRead] != state else { return }
        try? await Task.sleep(for: .seconds(20))
        await ReaderClient().prepare()
        preferences[Key.readyToRead] = state
    }

    private func pressed(_ slot: ShortcutCenter.Slot) {
        switch slot {
        case .capture, .systemArea: captures.start(.area)
        case .window: captures.start(.window)
        case .screen, .systemScreen: captures.start(.screen)
        case .lastArea: captures.start(.lastArea)
        case .delayed: captures.start(.area, after: preferences[Key.captureDelay])
        case .text: captures.start(.text)
        case .translate: captures.start(.translation)
        case .record, .systemPanel: if !recorder.toggle() { captures.start(.recording) }
        case .replay: replay.save()
        }
    }

    private func recordingChanged() {
        replay.isPaused = recorder.isBusy
        menu?.showRecording()
    }

    /// What becomes neither a copy nor a file.
    private func finish(_ selection: Selection, _ loader: ContentLoader) {
        switch selection.action {
        case .pin, .edit: Task { await keep(selection, loader) }
        case .read: reader.read(beside: selection.rect) { try await loader.original(of: selection) }
        case .translate: translations.open(selection, loader)
        case .scroll: scrolling.start(selection)
        case .record: recorder.prepare(selection)
        case .copy, .save: break
        }
    }

    /// An image from elsewhere, in the middle of the screen that the user is looking at.
    private func take(_ image: ImageContent, for purpose: ImageOpener.Purpose) {
        let area = Desktop.screen(at: Desktop.pointer).map { Desktop.flipped($0.visibleFrame) } ?? .zero, size = image.size
        let place = CGRect(
            x: max(area.minX, area.midX - size.width / 2), y: max(area.minY, area.midY - size.height / 2),
            width: min(size.width, area.width), height: min(size.height, area.height))
        switch purpose {
        case .pin: do { try pins.pin(image, at: place.origin) } catch { failed(error) }
        case .read:
            // The panel goes to the right of this, which is the middle.
            let left = area.midX - TextPanel.width / 2 - TextPanel.gap
            reader.read(beside: CGRect(x: left, y: area.minY + area.height / 4, width: 0, height: 0)) { image }
        case .translate: translations.open(image)
        case .edit: break
        }
    }

    private func keep(_ selection: Selection, _ loader: ContentLoader) async {
        do {
            let content = try await loader.load(selection)
            let id = history.keep(
                content.original, marks: content.marks, style: selection.style, kind: selection.window == nil ? .selection : .window,
                appName: selection.appName, bundleID: selection.bundleID, apps: content.apps)
            if selection.action == .edit { return await history.open(id) }
            try pins.pin(content.finished(), apps: content.apps, appName: selection.appName)
            history.forget(id)
        } catch {
            failed(error)
        }
    }

    /// Goes on with a capture whose thumbnail was in the corner.
    private func perform(_ action: ThumbnailView.Action, on thumbnail: Thumbnail) {
        if thumbnail.movieSeconds != nil { return StudioLink.show(.movie(thumbnail.file.path)) }
        guard let id = thumbnail.capture else { return }
        Task {
            if action == .edit { return await history.open(id) }
            defer { history.forget(id) }
            guard let entry = await history.stored(id) else { return }
            do {
                let capture = try await StoredCapture.load(entry, in: store)
                switch action {
                case .pin:
                    try pins.pin(capture.finished(), at: thumbnail.origin.origin, apps: entry.apps ?? [], appName: entry.appName)
                case .read: reader.read(beside: thumbnail.origin) { capture.original }
                case .translate: try translations.open(capture, at: thumbnail.origin)
                default: break
                }
            } catch {
                failed(error)
            }
        }
    }

    private func failed(_ error: any Error) {
        if case CaptureError.noPermission = error { return StudioLink.show(.onboarding) }
        Log.app.error("Capture was not finished: \(String(describing: error), privacy: .public)")
        Toast.show(L("error.capture"), symbol: "exclamationmark.triangle", seconds: 4)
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
        case .requestMicrophone: Task { await recorder.requestMicrophone() }
        case .requestCamera: Task { await recorder.requestCamera() }
        case .requestKeys: Task { await recorder.requestKeys() }
        case .refreshRecorderPermissions: Task { await RecorderAccess.refresh(preferences) }
        case .requestScrolling: Task { await ScrollPermission.request(preferences) }
        case .refreshScrolling: Task { await ScrollPermission.refresh(preferences) }
        case .suspendShortcuts: shortcuts.suspend()
        case .resumeShortcuts: shortcuts.resume()
        case .relaunch: Relauncher.relaunch()
        case .openImport(let id): opener.openImport(id)
        case .importBackdrop(let id): opener.importBackdrop(id)
        case .translateCapture(let id): translations.open(id)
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
