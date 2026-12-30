import AppKit
import ScreenshotKit

/// What there is to choose about a recording, for the bar, the window of the camera and the menu bar. A choice is made as soon
/// as it is clicked, and whoever shows it follows the preferences.
final class RecordMenus {
    /// In points. Scrolling on the window finds everything in between.
    private static let cameraSizes: [(name: String, size: Double)] = [("small", 100), ("medium", 144), ("large", 220), ("huge", 320)]

    let preferences: Preferences
    let devices: CaptureDeviceList
    /// The user wants the camera there, which may be the corner it is near to already.
    var onCorner: ((CameraCorner) -> Void)?
    /// Which keys were shown the last time they were shown.
    private var usualKeys = ShownKeys.shortcuts

    init(preferences: Preferences, devices: CaptureDeviceList) {
        self.preferences = preferences
        self.devices = devices
    }

    /// Switches the keys on the way they were before, or off.
    func toggleKeys() {
        let shown = preferences[Key.recordKeys]
        if shown != .off { usualKeys = shown }
        preferences[Key.recordKeys] = shown == .off ? usualKeys : .off
    }

    func microphone() -> NSMenu {
        let menu = NSMenu()
        add(devices.devices.microphones, Key.microphone, to: menu)
        return menu
    }

    func camera() -> NSMenu {
        let menu = NSMenu()
        add(devices.devices.cameras, Key.camera, to: menu)
        menu.addItem(.separator())
        for (shape, symbol) in [(CameraShape.circle, "circle"), (.square, "app")] {
            menu.addItem(choice(L("record.camera.shape.\(shape.rawValue)"), symbol, Key.cameraShape, shape))
        }
        menu.addItem(.separator())
        menu.addItem(submenu(L("record.camera.size"), Self.cameraSizes.map { name, size in
            choice(L("record.camera.size.\(name)"), nil, Key.cameraSize, size)
        }))
        menu.addItem(submenu(L("record.camera.corner"), CameraCorner.allCases.map { corner in
            let name = L("record.camera.corner.\(corner.rawValue)"), isNearest = preferences[Key.cameraCorner] == corner
            return NSMenuItem(name, isOn: isNearest) { [weak self] in
                self?.preferences[Key.cameraCorner] = corner
                self?.onCorner?(corner)
            }
        }))
        menu.addItem(toggle(L("record.camera.mirrored"), Key.cameraMirrored))
        return menu
    }

    /// For the window itself, which has no other switch.
    func cameraWindow() -> NSMenu {
        let menu = camera()
        menu.addItem(.separator())
        menu.addItem(NSMenuItem(L("record.camera.hide"), symbol: "video.slash") { [preferences] in preferences[Key.recordCamera] = false })
        return menu
    }

    func keys() -> NSMenu {
        let menu = NSMenu()
        for shown in ShownKeys.allCases {
            let item = choice(L("record.keys.\(shown.rawValue)"), nil, Key.recordKeys, shown)
            if shown != .off { item.subtitle = L("record.keys.\(shown.rawValue).note") }
            menu.addItem(item)
        }
        return menu
    }

    func format() -> NSMenu {
        let menu = NSMenu()
        for format in RecordFormat.allCases {
            let item = choice(format.name, nil, Key.recordFormat, format)
            item.subtitle = L("record.format.\(format.rawValue)")
            menu.addItem(item)
        }
        menu.addItem(.separator())
        menu.addItem(submenu(L("record.rate"), [30, 60].map { choice(L("record.rate.value", $0), nil, Key.recordRate, $0) }))
        menu.addItem(submenu(L("record.countdown"), [0, 3, 5].map { seconds in
            choice(seconds == 0 ? L("record.countdown.none") : L("record.countdown.value", seconds), nil, Key.recordCountdown, seconds)
        }))
        return menu
    }

    /// Whichever the system uses, or a certain one. One that is not connected any more is still the choice of the user.
    private func add(_ devices: [CaptureDevice], _ key: PreferenceKey<String>, to menu: NSMenu) {
        menu.addItem(choice(L("studio.recording.microphone.system"), nil, key, ""))
        if !devices.isEmpty { menu.addItem(.separator()) }
        for device in devices { menu.addItem(choice(device.name, nil, key, device.id)) }
    }

    private func choice<Value>(_ title: String, _ symbol: String?, _ key: PreferenceKey<Value>, _ value: Value) -> NSMenuItem {
        NSMenuItem(title, symbol: symbol, isOn: preferences[key] == value) { [preferences] in preferences[key] = value }
    }

    private func toggle(_ title: String, _ key: PreferenceKey<Bool>) -> NSMenuItem {
        NSMenuItem(title, isOn: preferences[key]) { [preferences] in preferences[key].toggle() }
    }

    private func submenu(_ title: String, _ items: [NSMenuItem]) -> NSMenuItem {
        let item = NSMenuItem(title: title, action: nil, keyEquivalent: ""), menu = NSMenu()
        for entry in items { menu.addItem(entry) }
        item.submenu = menu
        return item
    }
}
