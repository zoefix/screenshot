import ScreenshotKit
import SwiftUI

/// The settings, laid out like System Settings.
struct SettingsView: View {
    static let size = CGSize(width: 780, height: 716)
    private static let minimumHeight: CGFloat = 480

    @Environment(Studio.self) private var studio

    var body: some View {
        NavigationSplitView {
            SettingsSidebar().navigationSplitViewColumnWidth(200)
        } detail: {
            pane.navigationTitle(studio.navigation.pane.title)
        }
        .frame(width: Self.size.width)
        .frame(minHeight: Self.minimumHeight, maxHeight: .infinity)
    }

    @ViewBuilder private var pane: some View {
        switch studio.navigation.pane {
        case .general: GeneralPane()
        case .shortcuts: ShortcutsPane()
        case .capture: CapturePane()
        case .recording: RecordingPane()
        case .style: StylePane()
        case .translation: TranslationPane()
        case .history: HistoryPane()
        case .privacy: PrivacyPane()
        case .about: AboutPane()
        }
    }
}
