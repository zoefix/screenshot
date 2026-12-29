import Carbon.HIToolbox
import Observation
import ScreenshotKit

/// Records one shortcut at a time. The global ones rest meanwhile, or pressing them would take a screenshot.
@Observable
final class ShortcutRecorder {
    /// Passes the keyboard on to a recorder and returns how to stop that.
    typealias Listener = (ShortcutRecorder) -> () -> Void

    /// The shortcut being recorded.
    private(set) var slot: ShortcutSlot?
    /// The modifiers held down right now.
    private(set) var held = HotKey.Modifiers()
    /// The keys just pressed cannot be a global shortcut.
    private(set) var isRefused = false

    @ObservationIgnored private let preferences: PreferenceModel
    @ObservationIgnored private let send: (AgentCommand) -> Void
    @ObservationIgnored private let listen: Listener
    @ObservationIgnored private var stopListening: (() -> Void)?

    init(
        preferences: PreferenceModel, send: @escaping (AgentCommand) -> Void,
        listen: @escaping Listener = { KeyMonitor.listen(for: $0) }
    ) {
        self.preferences = preferences
        self.send = send
        self.listen = listen
    }

    func start(_ slot: ShortcutSlot) {
        guard self.slot != slot else { return }
        if self.slot == nil {
            send(.suspendShortcuts)
            stopListening = listen(self)
        }
        self.slot = slot
        held = []
        isRefused = false
    }

    func stop() {
        guard slot != nil else { return }
        slot = nil
        held = []
        isRefused = false
        stopListening?()
        stopListening = nil
        send(.resumeShortcuts)
    }

    func hold(_ modifiers: HotKey.Modifiers) { held = modifiers }

    /// Returns whether the keys were meant for the recorder.
    func press(_ hotKey: HotKey) -> Bool {
        guard let slot else { return false }
        let code = Int(hotKey.keyCode)
        // Tab takes the keyboard to the next control, as everywhere else.
        if code == kVK_Tab, hotKey.modifiers.isSubset(of: .shift) {
            stop()
            return false
        }
        if hotKey.modifiers.isEmpty, code == kVK_Escape {
            stop()
        } else if hotKey.modifiers.isEmpty, code == kVK_Delete || code == kVK_ForwardDelete {
            finish(slot, with: nil)
        } else if hotKey.isUsable {
            finish(slot, with: hotKey)
        } else {
            isRefused = true
        }
        return true
    }

    private func finish(_ slot: ShortcutSlot, with hotKey: HotKey?) {
        // Stored first, so the resident app never registers the old one again.
        preferences[slot.key] = hotKey
        stop()
    }
}
