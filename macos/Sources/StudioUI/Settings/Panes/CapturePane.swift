import ScreenshotKit
import SwiftUI

struct CapturePane: View {
    @Environment(Studio.self) private var studio

    var body: some View {
        let preferences = studio.preferences
        Form {
            Section {
                ExplainedToggle(
                    L("studio.capture.freeze"), note: L("studio.capture.freeze.note"),
                    isOn: preferences.binding(Key.freezeScreen))
                ExplainedToggle(
                    L("studio.capture.detect"), note: L("studio.capture.detect.note"),
                    isOn: preferences.binding(Key.detectElements))
                ExplainedToggle(
                    L("studio.capture.excludeOwn"), note: L("studio.capture.excludeOwn.note"),
                    isOn: preferences.binding(Key.excludeOwnWindows))
                Toggle(L("studio.capture.icons"), isOn: preferences.binding(Key.hideDesktopIcons))
                Toggle(L("studio.capture.pointer"), isOn: preferences.binding(Key.showCursor))
            }

            if Machine.capturesLight { Section { BrightRows() } }

            Section { ScrollingRows() }

            Section {
                Picker(L("studio.capture.delay"), selection: preferences.binding(Key.captureDelay)) {
                    ForEach([3, 5, 10], id: \.self) { Text(L("studio.capture.delay.seconds", $0)).tag($0) }
                }
                Picker(selection: preferences.binding(Key.colorFormat)) {
                    ForEach(ColorFormat.allCases, id: \.self) { Text($0.rawValue.uppercased()).tag($0) }
                } label: {
                    Text(L("studio.capture.color"))
                    Text(L("studio.capture.color.note"))
                }
            }

            Section(L("studio.capture.saving")) {
                SaveFolderRow()
                FileNameRow()
                ExplainedToggle(
                    L("studio.capture.perApp"), note: L("studio.capture.perApp.note"),
                    isOn: preferences.binding(Key.folderPerApp))
            }
        }
        .formStyle(.grouped)
        .glides(with: studio.lacksScrolling)
        .glides(with: preferences.lacksRoomForLight)
        .onAppear { studio.lookAfterScrolling() }
        .onReceive(NotificationCenter.default.publisher(for: NSApplication.didBecomeActiveNotification)) { _ in studio.lookAfterScrolling() }
    }
}
