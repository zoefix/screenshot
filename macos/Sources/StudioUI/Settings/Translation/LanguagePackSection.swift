import ScreenshotKit
import SwiftUI
import Translation

/// The languages that this Mac translates by itself. The system asks the user before it downloads one.
struct LanguagePackSection: View {
    let packs: LanguagePacks
    @Environment(Studio.self) private var studio
    @State private var order: TranslationSession.Configuration?
    /// The language that it is about.
    @State private var wanted = ""
    @State private var showsAll = false

    var body: some View {
        let _ = studio.preferences[Key.translateTarget]
        let target = TranslationLanguages.target(studio.preferences.store)
        Section {
            ForEach(packs.first) { row($0, target) }
            if !packs.others.isEmpty {
                DisclosureRow(L("translation.packs.others", packs.others.count), isOpen: $showsAll)
                if showsAll { ForEach(packs.others) { row($0, target) } }
            }
            HStack {
                Spacer()
                Button(L("translation.packs.manage")) { SystemSettings.openLanguages() }
            }
        } header: {
            Text(L("translation.packs", TranslationLanguages.name(of: target)))
        } footer: {
            Footnote(L("translation.packs.note"))
        }
        .task(id: target) { await packs.load(into: target) }
        // The user may have downloaded or removed some in System Settings.
        .onReceive(NotificationCenter.default.publisher(for: NSApplication.didBecomeActiveNotification)) { _ in
            Task { await packs.load(into: target) }
        }
        .translationTask(order, action: Self.preparing(wanted, in: packs))
    }

    /// Shows the dialog of the system if there is something to download. An error does not tell why the user has closed it.
    private nonisolated static func preparing(_ tag: String, in packs: LanguagePacks) -> (TranslationSession) async -> Void {
        { session in
            try? await session.prepareTranslation()
            await packs.dialogClosed(for: tag)
        }
    }

    private func row(_ pack: LanguagePack, _ target: String) -> some View {
        LabeledContent(TranslationLanguages.name(of: pack.id)) {
            if pack.state == .installed {
                Label { Text(L("translation.packs.installed")) } icon: {
                    Image(systemName: "checkmark.circle.fill").foregroundStyle(.green).accessibilityHidden(true)
                }
            } else if packs.ordered.contains(pack.id) {
                HStack(spacing: 6) {
                    ProgressView().controlSize(.small)
                    Text(L("translation.packs.loading")).foregroundStyle(.secondary)
                }
            } else {
                Button(L("translation.packs.download")) { download(pack, target) }
                    .accessibilityLabel(L("translation.packs.download") + " " + TranslationLanguages.name(of: pack.id))
            }
        }
    }

    private func download(_ pack: LanguagePack, _ target: String) {
        let source = Locale.Language(identifier: pack.id), goal = Locale.Language(identifier: target)
        wanted = pack.id
        if order?.source == source, order?.target == goal { order?.invalidate() } else { order = .init(source: source, target: goal) }
        packs.order(pack.id, into: target)
    }
}
