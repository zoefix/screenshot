import ScreenshotKit
import SwiftUI

struct AboutPane: View {
    @Environment(Studio.self) private var studio

    var body: some View {
        Form {
            Section {
                UpdateRow()
                AutomaticUpdatesToggle()
            } header: {
                VStack(spacing: 2) {
                    AppIcon(size: 96)
                    Text(AppIdentity.name)
                        .font(.title.weight(.semibold))
                        .foregroundStyle(.primary)
                    Text(L("studio.about.version", studio.updates.currentVersion))
                        .font(.callout)
                        .monospacedDigit()
                        .foregroundStyle(.secondary)
                        .textSelection(.enabled)
                }
                .frame(maxWidth: .infinity)
                .padding(.bottom, 12)
                .accessibilityElement(children: .combine)
            }

            Section {
                LabeledContent(L("studio.about.source")) {
                    PageLink(title: "GitHub", page: AppIdentity.repositoryURL)
                }
                LabeledContent(L("studio.about.license")) {
                    PageLink(title: "MIT", page: AppIdentity.repositoryURL.appending(path: "blob/main/LICENSE"))
                }
                if let notices = AppPaths.acknowledgements {
                    LabeledContent(L("studio.about.parts")) {
                        Button(L("studio.about.parts.show")) { NSWorkspace.shared.open(notices) }
                    }
                }
                LabeledContent {
                    Text(AppIdentity.bundleID).textSelection(.enabled)
                } label: {
                    Text(L("studio.about.identifier"))
                    Text(L("studio.about.identifier.note"))
                }
            } footer: {
                Footnote(L("studio.about.copyright"))
            }
        }
        .formStyle(.grouped)
    }
}

/// The same switch in both panes that talk about it.
struct AutomaticUpdatesToggle: View {
    @Environment(Studio.self) private var studio

    var body: some View {
        ExplainedToggle(
            L("studio.updates.automatic"), note: L("studio.updates.automatic.note"),
            isOn: studio.preferences.binding(Key.checkForUpdates))
    }
}

private struct PageLink: View {
    let title: String
    let page: URL

    var body: some View {
        Link(destination: page) {
            HStack(spacing: 3) {
                Text(title)
                Image(systemName: "arrow.up.right").imageScale(.small).accessibilityHidden(true)
            }
        }
        .help(page.absoluteString)
    }
}
