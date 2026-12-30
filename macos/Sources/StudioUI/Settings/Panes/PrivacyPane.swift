import ScreenshotKit
import SwiftUI

struct PrivacyPane: View {
    @Environment(Studio.self) private var studio

    var body: some View {
        let preferences = studio.preferences, isAllowed = preferences[Key.screenPermission]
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
            }

            Section {
                OccasionalPermission(L("record.microphone"), L("studio.privacy.microphone.purpose"), preferences[Key.microphonePermission]) {
                    SystemSettings.openMicrophone()
                }
                OccasionalPermission(L("record.camera"), L("studio.privacy.camera.purpose"), preferences[Key.cameraPermission]) {
                    SystemSettings.openCamera()
                }
                OccasionalPermission(L("studio.privacy.keys"), L("studio.privacy.keys.purpose"), preferences[Key.keysPermission]) {
                    SystemSettings.openInputMonitoring()
                }
            } header: {
                Text(L("studio.privacy.onDemand"))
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
        .onAppear { refresh() }
        .onReceive(NotificationCenter.default.publisher(for: NSApplication.didBecomeActiveNotification)) { _ in refresh() }
    }

    private func refresh() {
        studio.send(.refreshPermission)
        studio.send(.refreshRecorderPermissions)
    }
}

/// Something the app asks for only when it is needed for the first time. Nothing is wrong as long as that has not happened.
private struct OccasionalPermission: View {
    let name: String
    let purpose: String
    let state: AskedPermission
    let openSettings: () -> Void

    init(_ name: String, _ purpose: String, _ state: AskedPermission, openSettings: @escaping () -> Void) {
        self.name = name
        self.purpose = purpose
        self.state = state
        self.openSettings = openSettings
    }

    var body: some View {
        LabeledContent {
            switch state {
            case .granted: PermissionState(isAllowed: true)
            case .unknown: Text(L("studio.privacy.unasked"))
            case .denied:
                HStack {
                    Text(L("studio.privacy.missing"))
                    Button(L("action.openSettings"), action: openSettings)
                }
            }
        } label: {
            Text(name)
            Text(purpose)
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
