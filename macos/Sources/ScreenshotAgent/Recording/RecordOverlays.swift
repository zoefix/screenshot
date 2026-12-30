import AppKit
import ScreenshotKit

/// The windows of this app that belong into a recording: the camera, the keys, the clicks and what is drawn. They follow the
/// preferences, also while it is recorded.
final class RecordOverlays {
    /// Some of the windows have come or gone.
    var onChange: (() -> Void)?
    /// Drawing has begun or ended.
    var onDrawing: (() -> Void)?
    /// The user does not allow the app to see which keys are pressed.
    var onKeysMissing: (() -> Void)?
    /// Something is being recorded right now. Before that and during a pause, keys and clicks are nobody's business.
    var isLive = false {
        didSet {
            guard isLive != oldValue else { return }
            followClicks()
            followKeys()
        }
    }

    let drawing: DrawingBoard

    private let preferences: Preferences
    private let menus: RecordMenus
    private let display: Display
    /// Where the camera and the keys may be: nobody wants them on top of the menu bar or the Dock.
    private let stage: CGRect
    /// Without an identifier nothing has been asked of the camera yet: the user may still have to allow it.
    private var camera: (panel: CameraPanel, client: CameraClient, id: String?)?
    private var keys: KeyPanel?
    private var keyClient: (client: KeyClient, shown: ShownKeys)?
    private var rings: ClickRings?
    private var known: [CGWindowID] = []
    /// Once is enough, not after every pause.
    private var hasMissedKeys = false

    init(for target: RecordTarget, preferences: Preferences, menus: RecordMenus) {
        self.preferences = preferences
        self.menus = menus
        display = target.display
        let screen = Desktop.screen(at: CGPoint(x: target.area.midX, y: target.area.midY))
        let visible = screen.map { Desktop.flipped($0.visibleFrame).intersection(target.area) } ?? target.area
        stage = target.isWholeDisplay && !visible.isEmpty ? visible : target.area
        drawing = DrawingBoard(in: target.area, preferences: preferences)
        drawing.onChange = { [weak self] in
            self?.announce()
            self?.onDrawing?()
        }
        menus.onCorner = { [weak self] in self?.camera?.panel.rest(in: $0) }
    }

    var windows: [CGWindowID] {
        [camera.map { CGWindowID($0.panel.windowNumber) }, keys?.windowID, rings?.windowID, drawing.windowID].compactMap { $0 }
    }

    /// The preferences have changed, or what the user allows.
    func follow() {
        followCamera()
        followClicks()
        followKeys()
        announce()
    }

    /// The camera is off at once.
    func close() {
        onChange = nil
        onDrawing = nil
        camera?.client.close()
        camera?.panel.disappear()
        camera = nil
        keyClient?.client.close()
        keyClient = nil
        keys?.close()
        keys = nil
        rings?.close()
        rings = nil
        drawing.close()
    }

    private func announce() {
        guard windows != known else { return }
        known = windows
        onChange?()
    }

    // MARK: Each of them

    private func followCamera() {
        guard preferences[Key.recordCamera], preferences[Key.cameraPermission] != .denied else {
            camera?.client.close()
            camera?.panel.disappear()
            camera = nil
            return
        }
        if camera == nil {
            let panel = CameraPanel(in: stage, preferences: preferences), client = CameraClient()
            panel.menuToShow = { [menus] in menus.cameraWindow() }
            client.onPicture = { [weak panel] in panel?.show($0) }
            camera = (panel, client, nil)
            panel.appear()
        }
        camera?.panel.follow()
        let wanted = preferences[Key.camera]
        guard preferences[Key.cameraPermission] == .granted, camera?.id != wanted else { return }
        camera?.id = wanted
        camera?.client.watch(wanted)
    }

    private func followClicks() {
        if preferences[Key.recordClicks], rings == nil { rings = ClickRings(on: display) }
        if !preferences[Key.recordClicks] {
            rings?.close()
            rings = nil
        }
        rings?.isActive = isLive
    }

    private func followKeys() {
        let shown = preferences[Key.recordKeys]
        if shown != .off, keys == nil { keys = KeyPanel(in: stage) }
        if shown == .off {
            keys?.close()
            keys = nil
        }
        guard isLive, shown != .off else {
            keyClient?.client.close()
            keyClient = nil
            return
        }
        guard keyClient?.shown != shown else { return }
        keyClient?.client.close()
        let client = KeyClient()
        client.onStroke = { [weak self] in self?.keys?.show($0) }
        keyClient = (client, shown)
        Task {
            guard !(await client.watch(shown)), keyClient?.client === client, !hasMissedKeys else { return }
            hasMissedKeys = true
            onKeysMissing?()
        }
    }
}
