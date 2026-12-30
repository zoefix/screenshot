import Observation
import ScreenshotKit
import SwiftUI

/// The preferences as SwiftUI sees them: a view that reads one is drawn again when any process changes it.
@Observable
final class PreferenceModel {
    let store: Preferences
    @ObservationIgnored private var changes: AnyObject?
    /// Goes up with every change. Reading a preference reads this too, which is what makes views follow it.
    private var revision = 0

    init(store: Preferences) {
        self.store = store
        changes = store.observe { [weak self] _ in self?.revision += 1 }
    }

    subscript<Value>(key: ScreenshotKit.PreferenceKey<Value>) -> Value {
        get {
            _ = revision
            return store[key]
        }
        set {
            store[key] = newValue
            revision += 1
        }
    }

    func binding<Value>(_ key: ScreenshotKit.PreferenceKey<Value>) -> Binding<Value> {
        Binding { self[key] } set: { self[key] = $0 }
    }

    func reset<Value>(_ key: ScreenshotKit.PreferenceKey<Value>) {
        store.reset(key)
        revision += 1
    }

    /// Everything about looks but the style, all at once.
    var styleSettings: StyleSettings {
        get {
            _ = revision
            return StyleSettings(store)
        }
        set {
            newValue.store(in: store)
            revision += 1
        }
    }

    /// The look every finished image gets.
    var look: OutputLook { look(for: self[Key.outputStyle]) }

    func look(for style: OutputStyle) -> OutputLook {
        _ = revision
        return OutputLook(preferences: store, style: style)
    }
}
