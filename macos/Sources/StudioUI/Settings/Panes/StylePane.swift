import ScreenshotKit
import SwiftUI

struct StylePane: View {
    @Environment(Studio.self) private var studio

    var body: some View {
        let preferences = studio.preferences, style = preferences[Key.outputStyle]
        Form {
            Section {
                StylePreview(look: preferences.look)
                    .glides(with: preferences[Key.shadow])
                    .listRowInsets(EdgeInsets(top: 8, leading: 8, bottom: 8, trailing: 8))
                LabeledContent(L("studio.style.style")) {
                    HStack(spacing: 12) {
                        Picker(L("studio.style.style"), selection: preferences.binding(Key.outputStyle)) {
                            ForEach(OutputStyle.allCases, id: \.self) { Text(L("studio.style.\($0.rawValue)")).tag($0) }
                        }
                        .pickerStyle(.segmented)
                        .labelsHidden()
                        .fixedSize()
                        PresetMenu(style: preferences.binding(Key.outputStyle))
                    }
                }
            } footer: {
                Footnote(L("studio.style.\(style.rawValue).note"))
            }

            if style != .plain { Section(L("studio.style.shape")) { ShapeRows(style: style) } }
            if style == .backdrop { Section(L("studio.style.backdrop")) { BackdropRows() } }

            Section(L("studio.style.output")) { FormatRows() }
        }
        .formStyle(.grouped)
        .glides(with: style)
        .glides(with: preferences[Key.imageFormat])
    }
}

/// Corners and shadow.
struct ShapeRows: View {
    let style: OutputStyle
    @Environment(Studio.self) private var studio

    var body: some View {
        let preferences = studio.preferences, follows = preferences[Key.followSystemCorners]
        ExplainedToggle(
            L("studio.style.follow"), note: L("studio.style.follow.note"),
            isOn: preferences.binding(Key.followSystemCorners))
        ValueSlider(
            title: L("studio.style.radius"), value: radius, range: 0...40,
            text: L("studio.value.points", Int(radius.wrappedValue)))
            .disabled(follows)
        Picker(L("studio.style.shadow"), selection: preferences.binding(Key.shadow)) {
            ForEach(ShadowChoice.allCases, id: \.self) { Text(L("studio.shadow.\($0.rawValue)")).tag($0) }
        }
        if style == .transparent {
            ValueSlider(
                title: L("studio.style.padding"), note: L("studio.style.padding.note"), value: room, range: OutputLook.shadowRoom,
                text: L("studio.value.points", Int(room.wrappedValue.rounded())))
                .disabled(preferences[Key.shadow] == .none)
        }
    }

    /// While the corners follow the system, the slider shows where that is.
    private var radius: Binding<Double> {
        let preferences = studio.preferences
        return Binding {
            preferences[Key.followSystemCorners] ? OutputLook.systemCornerRadius : preferences[Key.cornerRadius]
        } set: {
            preferences[Key.cornerRadius] = $0.rounded()
        }
    }

    /// Without a shadow there is no room for one either, and the slider shows that.
    private var room: Binding<Double> {
        let preferences = studio.preferences
        return Binding {
            preferences[Key.shadow] == .none ? 0 : preferences[Key.shadowRoom]
        } set: {
            preferences[Key.shadowRoom] = $0.rounded()
        }
    }
}

/// The file an image becomes.
struct FormatRows: View {
    @Environment(Studio.self) private var studio

    var body: some View {
        let preferences = studio.preferences, format = preferences[Key.imageFormat]
        Picker(L("studio.style.format"), selection: preferences.binding(Key.imageFormat)) {
            ForEach(ImageFormat.allCases, id: \.self) { Text($0.displayName).tag($0) }
        }
        if !format.hasTransparency, preferences[Key.outputStyle] == .transparent {
            Notice(L("studio.style.format.opaque", format.displayName))
        }
        if format.hasQuality {
            ValueSlider(
                title: L("studio.style.quality"), value: quality, range: 10...100,
                text: L("studio.value.percent", Int(quality.wrappedValue)))
        }
        Picker(L("studio.style.scale"), selection: preferences.binding(Key.imageScale)) {
            ForEach(ImageScale.allCases, id: \.self) { Text(L("studio.scale.\($0.rawValue)")).tag($0) }
        }
        Picker(L("studio.style.colors"), selection: preferences.binding(Key.colorProfile)) {
            ForEach(ColorProfile.allCases, id: \.self) { Text(L("studio.colors.\($0.rawValue)")).tag($0) }
        }
        Toggle(L("studio.style.copy"), isOn: preferences.binding(Key.copyWhenSaving))
    }

    /// Stored as a fraction, shown in percent.
    private var quality: Binding<Double> {
        let preferences = studio.preferences
        return Binding {
            (preferences[Key.imageQuality] * 100).rounded()
        } set: {
            preferences[Key.imageQuality] = $0.rounded() / 100
        }
    }
}
