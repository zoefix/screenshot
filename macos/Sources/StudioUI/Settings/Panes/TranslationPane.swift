import ScreenshotCore
import ScreenshotKit
import SwiftUI

struct TranslationPane: View {
    @Environment(Studio.self) private var studio

    var body: some View {
        let preferences = studio.preferences
        Form {
            LanguageSection()

            Section {
                Picker(selection: preferences.binding(Key.translateEngine)) {
                    ForEach(TranslationEngine.allCases, id: \.self) { Text(L("translation.engine.\($0.rawValue)")).tag($0) }
                } label: {
                    Text(L("translation.engine"))
                    Text(L("translation.engine.\(preferences[Key.translateEngine].rawValue).note"))
                }
            }

            switch preferences[Key.translateEngine] {
            case .system: EmptyView()
            case .cloud, .local: ModelSection(setup: studio.models)
            case .assistant: AssistantSection(setup: studio.assistants)
            }
            LanguagePackSection(packs: studio.packs)
            GlossarySection()

            if [.cloud, .assistant].contains(preferences[Key.translateEngine]) {
                Section {
                    ExcludedAppRows(key: Key.modelExcludedApps, message: L("translation.excluded.message"))
                } header: {
                    Text(L("translation.excluded"))
                } footer: {
                    Footnote(L("translation.excluded.note"))
                }
            }
        }
        .formStyle(.grouped)
        .glides(with: preferences[Key.translateEngine])
        .glides(with: preferences[Key.modelExcludedApps])
    }
}

/// What to translate into.
private struct LanguageSection: View {
    @Environment(Studio.self) private var studio

    var body: some View {
        let preferences = studio.preferences
        let target = TranslationLanguages.target(preferences.store), second = TranslationLanguages.second(preferences.store)
        // Reading them through the model makes the view follow them.
        let _ = (preferences[Key.translateTarget], preferences[Key.translateSecond])
        Section {
            Picker(L("translation.target"), selection: Binding { target } set: { preferences[Key.translateTarget] = $0 }) {
                languages(except: nil)
            }
            Picker(selection: Binding { second } set: { preferences[Key.translateSecond] = $0 }) {
                languages(except: target)
            } label: {
                Text(L("translation.second"))
                Text(L("translation.second.note", TranslationLanguages.name(of: target)))
            }
        }
    }

    /// Everybody finds a language best by the name it has for those who speak it.
    private func languages(except excluded: String?) -> some View {
        ForEach(translationLanguages().filter { language in excluded.map { !isSameLanguage(one: $0, other: language.tag) } ?? true }, id: \.tag) {
            Text($0.name).tag($0.tag)
        }
    }
}
