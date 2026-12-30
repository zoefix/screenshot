import AVFoundation
import ScreenshotKit
import SwiftUI

struct RecordingPane: View {
    @Environment(Studio.self) private var studio
    @State private var devices = CaptureDevices()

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
                Toggle(L("record.microphone"), isOn: asking(Key.recordMicrophone, .requestMicrophone))
                if preferences[Key.recordMicrophone] { picker(L("studio.recording.microphone"), devices.microphones, Key.microphone) }
                if preferences[Key.microphonePermission] == .denied {
                    MissingPermission(L("studio.recording.microphone.denied")) { SystemSettings.openMicrophone() }
                }
            }
            .disabled(isAnimation)

            camera
            screen
            replay
        }
        .formStyle(.grouped)
        .glides(with: preferences[Key.recordFormat])
        .glides(with: preferences[Key.recordMicrophone])
        .glides(with: preferences[Key.recordCamera])
        .glides(with: preferences[Key.recordKeys])
        .glides(with: preferences[Key.replay])
        .task {
            devices.cameras = connected([.builtInWideAngleCamera, .external], .video)
            devices.microphones = connected([.microphone], .audio)
        }
        .onAppear { studio.send(.refreshRecorderPermissions) }
        .onReceive(NotificationCenter.default.publisher(for: NSApplication.didBecomeActiveNotification)) { _ in
            studio.send(.refreshRecorderPermissions)
        }
    }

    private var camera: some View {
        let preferences = studio.preferences
        return Section {
            ExplainedToggle(L("record.camera"), note: L("studio.recording.camera.note"), isOn: asking(Key.recordCamera, .requestCamera))
            if preferences[Key.recordCamera] {
                picker(L("studio.recording.camera"), devices.cameras, Key.camera)
                Picker(L("record.camera.shape"), selection: preferences.binding(Key.cameraShape)) {
                    ForEach(CameraShape.allCases, id: \.self) { Text(L("record.camera.shape.\($0.rawValue)")).tag($0) }
                }
                ExplainedToggle(
                    L("record.camera.mirrored"), note: L("studio.recording.camera.mirrored.note"), isOn: preferences.binding(Key.cameraMirrored))
            }
            if preferences[Key.cameraPermission] == .denied {
                MissingPermission(L("studio.recording.camera.denied")) { SystemSettings.openCamera() }
            }
        }
    }

    /// What is to be seen besides the screen itself, and what happens before and after.
    private var screen: some View {
        let preferences = studio.preferences
        return Section {
            Toggle(L("record.pointer"), isOn: preferences.binding(Key.recordPointer))
            ExplainedToggle(L("record.clicks"), note: L("studio.recording.clicks.note"), isOn: preferences.binding(Key.recordClicks))
            Picker(selection: keys) {
                ForEach(ShownKeys.allCases, id: \.self) { Text(L("record.keys.\($0.rawValue)")).tag($0) }
            } label: {
                Text(L("record.keys"))
                Text(L("studio.recording.keys.\(preferences[Key.recordKeys].rawValue)"))
            }
            if preferences[Key.recordKeys] != .off, preferences[Key.keysPermission] == .denied {
                MissingPermission(L("studio.recording.keys.denied")) { SystemSettings.openInputMonitoring() }
            }
            Picker(L("record.countdown"), selection: preferences.binding(Key.recordCountdown)) {
                ForEach([0, 3, 5], id: \.self) { Text($0 == 0 ? L("record.countdown.none") : L("record.countdown.value", $0)).tag($0) }
            }
            ExplainedToggle(L("studio.recording.copy"), note: L("studio.recording.copy.note"), isOn: preferences.binding(Key.copyRecording))
        }
    }

    private var replay: some View {
        let preferences = studio.preferences
        return Section {
            ExplainedToggle(L("replay"), note: L("studio.recording.replay.note"), isOn: preferences.binding(Key.replay))
            if preferences[Key.replay] {
                Picker(L("studio.recording.replay.seconds"), selection: preferences.binding(Key.replaySeconds)) {
                    ForEach([15, 30, 60], id: \.self) { Text(L("record.countdown.value", $0)).tag($0) }
                }
            }
        }
    }

    // The resident app asks for the permissions: they belong to that, not to Studio.

    private func asking(_ key: ScreenshotKit.PreferenceKey<Bool>, _ command: AgentCommand) -> Binding<Bool> {
        let preferences = studio.preferences
        return Binding { preferences[key] } set: { isOn in
            preferences[key] = isOn
            if isOn { studio.send(command) }
        }
    }

    private var keys: Binding<ShownKeys> {
        let preferences = studio.preferences
        return Binding { preferences[Key.recordKeys] } set: { shown in
            preferences[Key.recordKeys] = shown
            if shown != .off { studio.send(.requestKeys) }
        }
    }

    private func picker(_ title: String, _ devices: [CaptureDevice], _ key: ScreenshotKit.PreferenceKey<String>) -> some View {
        Picker(title, selection: studio.preferences.binding(key)) {
            Text(L("studio.recording.microphone.system")).tag("")
            ForEach(devices) { Text($0.name).tag($0.id) }
        }
    }

    private func connected(_ types: [AVCaptureDevice.DeviceType], _ media: AVMediaType) -> [CaptureDevice] {
        AVCaptureDevice.DiscoverySession(deviceTypes: types, mediaType: media, position: .unspecified).devices.map {
            CaptureDevice(id: $0.uniqueID, name: $0.localizedName)
        }
    }
}

/// What the system does not allow, and the way to change that.
private struct MissingPermission: View {
    let text: String
    let open: () -> Void

    init(_ text: String, open: @escaping () -> Void) {
        self.text = text
        self.open = open
    }

    var body: some View {
        HStack {
            Notice(text)
            Spacer()
            Button(L("studio.recording.openSettings"), action: open)
        }
    }
}
