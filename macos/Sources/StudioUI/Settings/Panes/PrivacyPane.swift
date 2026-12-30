import ScreenshotKit
import SwiftUI

struct PrivacyPane: View {
    @Environment(Studio.self) private var studio

    var body: some View {
        let isAllowed = studio.preferences[Key.screenPermission]
        // Read through the model, so that the view follows it.
        let _ = studio.preferences[Key.modelConsent]
        let consent = ModelConsent(studio.preferences.store), hosts = consent.hosts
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

            if !hosts.isEmpty {
                Section {
                    ForEach(hosts, id: \.self) { host in
                        LabeledContent { Button(L("studio.privacy.models.stop")) { consent.remove(host) } } label: { Text(verbatim: host) }
                    }
                } header: {
                    Text(L("studio.privacy.models"))
                } footer: {
                    Footnote(L("studio.privacy.models.note"))
                }
            }
        }
        .formStyle(.grouped)
        .glides(with: isAllowed)
        .glides(with: hosts)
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
