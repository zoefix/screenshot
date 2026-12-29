import ScreenshotKit
import SwiftUI

struct SettingsSidebar: View {
    private nonisolated enum Focus { case panes, search }

    @Environment(Studio.self) private var studio
    @FocusState private var focus: Focus?

    var body: some View {
        @Bindable var navigation = studio.navigation
        let matches = SettingsSearch.matches(for: navigation.query)
        List(selection: selection) {
            ForEach(matches) { SidebarRow(match: $0).tag($0.pane) }
        }
        .focused($focus, equals: .panes)
        .overlay {
            if matches.isEmpty {
                ContentUnavailableView {
                    Label(L("studio.search.none"), systemImage: "magnifyingglass")
                } description: {
                    Text(L("studio.search.none.note"))
                }
            }
        }
        // The window has a fixed width and always room for the sidebar.
        .toolbar(removing: .sidebarToggle)
        .searchable(text: $navigation.query, placement: .sidebar, prompt: Text(L("studio.search.prompt")))
        .searchFocused($focus, equals: .search)
        // The arrow keys walk through the panes as soon as the window opens.
        .defaultFocus($focus, .panes)
        .onSubmit(of: .search) {
            if let first = matches.first { navigation.pane = first.pane }
        }
        .onChange(of: navigation.searchRequests) { focus = .search }
    }

    /// A click on the empty part of the list must not leave the window without a pane.
    private var selection: Binding<SettingsPane?> {
        Binding { studio.navigation.pane } set: { if let pane = $0 { studio.navigation.pane = pane } }
    }
}

private struct SidebarRow: View {
    let match: SettingsSearch.Match

    var body: some View {
        Label {
            VStack(alignment: .leading, spacing: 1) {
                Text(match.pane.title)
                if !match.settings.isEmpty {
                    Text(match.settings.joined(separator: " · "))
                        .font(.caption)
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                }
            }
        } icon: {
            SymbolTile(symbol: match.pane.symbol, color: match.pane.color)
        }
    }
}
