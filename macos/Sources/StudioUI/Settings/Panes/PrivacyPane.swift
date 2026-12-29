import ScreenshotKit
import SwiftUI

struct PrivacyPane: View {
    @Environment(Studio.self) private var studio

    var body: some View {
        let isAllowed = studio.preferences[Key.screenPermission]
        Form {
            Section {
                LabeledContent {
                    PermissionState(isAllowed: isAllowed)
                } label: {
                    Text(L("permission.screen.name"))
                    Text(L("studio.privacy.purpose"))
                }
                HStack {
                    Spacer()
                    if !isAllowed { Button(L("studio.privacy.setUp")) { studio.show(.onboarding) } }
                    Button(L("action.openSettings")) { SystemSettings.openScreenRecording() }
                }
            } header: {
                Text(L("studio.privacy.permission"))
            } footer: {
                Footnote(L("studio.privacy.nothingElse"))
            }

            Section(L("studio.privacy.network")) {
                Text(L("studio.privacy.network.note")).fixedSize(horizontal: false, vertical: true)
                AutomaticUpdatesToggle()
            }
        }
        .formStyle(.grouped)
        .glides(with: isAllowed)
        .onAppear { studio.send(.refreshPermission) }
        .onReceive(NotificationCenter.default.publisher(for: NSApplication.didBecomeActiveNotification)) { _ in
            studio.send(.refreshPermission)
        }
    }
}

private struct PermissionState: View {
    let isAllowed: Bool

    var body: some View {
        Label {
            Text(L(isAllowed ? "studio.privacy.allowed" : "studio.privacy.missing"))
        } icon: {
            Image(systemName: isAllowed ? "checkmark.circle.fill" : "exclamationmark.triangle.fill")
                .foregroundStyle(isAllowed ? Color.green : Color.orange)
                .contentTransition(.symbolEffect(.replace))
        }
    }
}
