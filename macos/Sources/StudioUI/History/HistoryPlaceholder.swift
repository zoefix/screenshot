import ScreenshotKit
import SwiftUI

/// Says why there is nothing to see, and what to do about it.
struct HistoryPlaceholder: View {
    let model: HistoryModel
    @Environment(Studio.self) private var studio

    var body: some View {
        let preferences = studio.preferences
        if model.count > 0 {
            ContentUnavailableView {
                Label(L("history.none"), systemImage: "magnifyingglass")
            } description: {
                Text(L(preferences[Key.historyReadsText] ? "history.none.note" : "history.none.note.text"))
            } actions: {
                Button(L("history.none.all")) { model.filter = HistoryFilter() }
                if !preferences[Key.historyReadsText] {
                    Button(L("menu.settings")) { studio.show(.settings(.history)) }
                }
            }
        } else if preferences[Key.keepsHistory] {
            ContentUnavailableView {
                Label(L("history.empty"), systemImage: "photo.stack")
            } description: {
                Text(L("history.empty.note"))
            }
        } else {
            ContentUnavailableView {
                Label(L("history.off"), systemImage: "clock.badge.xmark")
            } description: {
                Text(L("history.off.note"))
            } actions: {
                Button(L("history.off.turnOn")) { preferences[Key.keepsHistory] = true }
            }
        }
    }
}
