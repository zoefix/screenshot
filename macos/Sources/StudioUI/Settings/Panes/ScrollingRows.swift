import ScreenshotKit
import SwiftUI

/// Long captures that scroll by themselves, and what macOS wants for that. Its parts are rows of the section around it.
struct ScrollingRows: View {
    @Environment(Studio.self) private var studio

    var body: some View {
        ExplainedToggle(L("studio.capture.scrolls"), note: L("studio.capture.scrolls.note"), isOn: studio.scrollsItself)
        if studio.lacksScrolling {
            HStack {
                if SystemSettings.controlsSingleApps {
                    // The user may have allowed just the right apps, which nobody can find out here.
                    Footnote(L("studio.capture.scrolls.single", SystemSettings.controlName))
                } else {
                    Notice(L("studio.capture.scrolls.missing", SystemSettings.controlName))
                }
                Spacer()
                Button(L("action.openSettings")) { SystemSettings.openControl() }
            }
        }
    }
}

// The permission belongs to the resident app, so only that can ask for it or look whether it is there.
extension Studio {
    /// Switching it on asks for the permission right there.
    var scrollsItself: Binding<Bool> {
        Binding { self.preferences[Key.scrollsItself] } set: { isOn in
            self.preferences[Key.scrollsItself] = isOn
            if isOn { self.send(.requestScrolling) }
        }
    }

    var lacksScrolling: Bool { preferences[Key.scrollsItself] && preferences[Key.scrollPermission] == .denied }

    /// The user may just have been to System Settings.
    func lookAfterScrolling() { if preferences[Key.scrollsItself] { send(.refreshScrolling) } }
}
