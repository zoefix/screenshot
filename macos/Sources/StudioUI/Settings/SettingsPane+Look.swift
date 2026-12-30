import ScreenshotKit
import SwiftUI

extension SettingsPane {
    var title: String { L("studio.pane.\(rawValue)") }

    var symbol: String {
        switch self {
        case .general: "gearshape.fill"
        case .shortcuts: "command"
        case .capture: "viewfinder"
        case .recording: "video.fill"
        case .style: "app.shadow"
        case .translation: "translate"
        case .history: "clock.fill"
        case .privacy: "hand.raised.fill"
        case .about: "info.circle.fill"
        }
    }

    var color: Color {
        switch self {
        case .general, .about: .gray
        case .shortcuts: .indigo
        case .capture, .privacy: .blue
        case .recording: .red
        case .style: .purple
        case .translation: .green
        case .history: .teal
        }
    }
}
