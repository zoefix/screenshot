import ScreenshotKit
import SwiftUI

/// Files that keep what is brighter than white, for Macs that can capture it. Its parts are rows of the section around it.
struct BrightRows: View {
    @Environment(Studio.self) private var studio

    var body: some View {
        let preferences = studio.preferences, format = preferences[Key.imageFormat]
        ExplainedToggle(L("studio.capture.hdr"), note: L("studio.capture.hdr.note"), isOn: preferences.binding(Key.brightCaptures))
        if preferences.lacksRoomForLight {
            HStack {
                Notice(L("studio.capture.hdr.format", format.displayName))
                Spacer()
                Button(L("studio.capture.hdr.use", ImageFormat.heic.displayName)) { preferences[Key.imageFormat] = .heic }
            }
        }
    }
}

extension PreferenceModel {
    /// The user wants it, but the format of the files cannot hold it.
    var lacksRoomForLight: Bool { self[Key.brightCaptures] && !self[Key.imageFormat].holdsLight }
}
