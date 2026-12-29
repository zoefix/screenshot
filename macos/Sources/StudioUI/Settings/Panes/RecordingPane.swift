import AVFoundation
import ScreenshotKit
import SwiftUI

struct RecordingPane: View {
    @Environment(Studio.self) private var studio
    @State private var microphones: [(id: String, name: String)] = []

    var body: some View {
        let preferences = studio.preferences, isAnimation = preferences[Key.recordFormat].movie.isAnimation
        Form {
            Section {
                Picker(selection: preferences.binding(Key.recordFormat)) {
                    ForEach(RecordFormat.allCases, id: \.self) { Text($0.name).tag($0) }
                } label: {
                    Text(L("movie.format"))
                    Text(L("record.format.\(preferences[Key.recordFormat].rawValue)"))
                }
                if !isAnimation {
                    Picker(L("record.rate"), selection: preferences.binding(Key.recordRate)) {
                        ForEach([30, 60], id: \.self) { Text(L("record.rate.value", $0)).tag($0) }
                    }
                    Picker(L("studio.style.scale"), selection: preferences.binding(Key.recordScale)) {
                        ForEach(ImageScale.allCases, id: \.self) { Text(L("studio.scale.\($0.rawValue)")).tag($0) }
                    }
                }
            }

            Section(L("studio.recording.sound")) {
                Toggle(L("record.systemSound"), isOn: preferences.binding(Key.recordSystemSound))
                Toggle(L("record.microphone"), isOn: microphone)
                if preferences[Key.recordMicrophone] {
                    Picker(L("studio.recording.microphone"), selection: preferences.binding(Key.microphone)) {
                        Text(L("studio.recording.microphone.system")).tag("")
                        ForEach(microphones, id: \.id) { Text($0.name).tag($0.id) }
                    }
                }
                if preferences[Key.microphonePermission] == .denied {
                    HStack {
                        Notice(L("studio.recording.microphone.denied"))
                        Spacer()
                        Button(L("studio.recording.openSettings")) { SystemSettings.openMicrophone() }
                    }
                }
            }
            .disabled(isAnimation)

            Section {
                Toggle(L("record.pointer"), isOn: preferences.binding(Key.recordPointer))
                ExplainedToggle(L("record.clicks"), note: L("studio.recording.clicks.note"), isOn: preferences.binding(Key.recordClicks))
                Picker(L("record.countdown"), selection: preferences.binding(Key.recordCountdown)) {
                    ForEach([0, 3, 5], id: \.self) { Text($0 == 0 ? L("record.countdown.none") : L("record.countdown.value", $0)).tag($0) }
                }
                ExplainedToggle(L("studio.recording.copy"), note: L("studio.recording.copy.note"), isOn: preferences.binding(Key.copyRecording))
            }
        }
        .formStyle(.grouped)
        .glides(with: preferences[Key.recordFormat])
        .glides(with: preferences[Key.recordMicrophone])
        .task { microphones = Self.connected() }
    }

    /// The resident app asks for the permission: it belongs to that, not to Studio.
    private var microphone: Binding<Bool> {
        let preferences = studio.preferences
        return Binding { preferences[Key.recordMicrophone] } set: { isOn in
            preferences[Key.recordMicrophone] = isOn
            if isOn { studio.send(.requestMicrophone) }
        }
    }

    private static func connected() -> [(id: String, name: String)] {
        AVCaptureDevice.DiscoverySession(deviceTypes: [.microphone], mediaType: .audio, position: .unspecified).devices.map { ($0.uniqueID, $0.localizedName) }
    }
}
