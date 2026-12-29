import ScreenshotKit
import SwiftUI

struct GeneralPane: View {
    private static let offeredSeconds = [3, 6, 10, 20, 30]

    @Environment(Studio.self) private var studio

    var body: some View {
        let preferences = studio.preferences, showsThumbnail = preferences[Key.showThumbnail]
        Form {
            Section {
                Picker(L("studio.general.language"), selection: preferences.binding(Key.language)) {
                    Text(L("studio.language.system")).tag(AppLanguage.system)
                    Divider()
                    ForEach(AppLanguage.allCases.filter { $0 != .system }, id: \.self) { language in
                        Text(L("studio.language.\(language.rawValue)")).tag(language)
                    }
                }
                if studio.needsRelaunch {
                    LabeledContent {
                        Button(L("studio.general.relaunch")) { studio.relaunch() }
                    } label: {
                        Footnote(L("studio.general.language.note"))
                    }
                }
            }

            Section { Toggle(L("studio.general.login"), isOn: preferences.binding(Key.launchAtLogin)) }

            Section(L("studio.general.thumbnail")) {
                ExplainedToggle(
                    L("studio.general.thumbnail.show"), note: L("studio.general.thumbnail.note"),
                    isOn: preferences.binding(Key.showThumbnail))
                Picker(L("studio.general.thumbnail.side"), selection: preferences.binding(Key.thumbnailSide)) {
                    ForEach([ThumbnailSide.left, .right], id: \.self) { side in
                        Text(L("studio.general.thumbnail.\(side.rawValue)")).tag(side)
                    }
                }
                .disabled(!showsThumbnail)
                Picker(L("studio.general.thumbnail.seconds"), selection: preferences.binding(Key.thumbnailSeconds)) {
                    ForEach(seconds(including: preferences[Key.thumbnailSeconds]), id: \.self) { seconds in
                        Text(L("studio.general.thumbnail.seconds.value", seconds)).tag(seconds)
                    }
                }
                .disabled(!showsThumbnail)
            }
        }
        .formStyle(.grouped)
        .glides(with: studio.needsRelaunch)
        .glides(with: showsThumbnail)
    }

    /// A value that is not on offer, set by hand, still has to show up.
    private func seconds(including current: Int) -> [Int] {
        let offered = Self.offeredSeconds
        return offered.contains(current) ? offered : (offered + [current]).sorted()
    }
}
