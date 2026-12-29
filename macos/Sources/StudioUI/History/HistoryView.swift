import ScreenshotKit
import SwiftUI

/// The content of the history window: the grid, a large capture in front of it, and what there is to say about them.
struct HistoryView: View {
    let model: HistoryModel
    @State private var isTargeted = false

    var body: some View {
        let isViewing = model.viewer.entry != nil
        ZStack {
            HistoryGrid(model: model).ignoresSafeArea().accessibilityHidden(isViewing)
            if let days = model.days, days.isEmpty { HistoryPlaceholder(model: model) }
            if isViewing { HistoryPreview(model: model).transition(.opacity) }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .overlay { if isTargeted, !model.drag.isUnderway { DropTarget() } }
        .overlay(alignment: .top) { HistoryStatus(model: model) }
        .glides(with: isViewing)
        .glides(with: isTargeted)
        .onDrop(of: HistoryImport.types, isTargeted: $isTargeted) { model.importImages($0) }
        .modifier(HistoryAlerts(model: model))
        .task { await model.follow() }
    }
}

/// Says that images may be dropped here.
private struct DropTarget: View {
    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 14, style: .continuous)
        Label(L("history.drop"), systemImage: "photo.badge.plus")
            .font(.title3.weight(.medium))
            .padding(.horizontal, 22)
            .frame(height: 48)
            .glassEffect(.regular, in: .capsule)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background { shape.fill(Color.accentColor.opacity(0.08)) }
            .overlay { shape.strokeBorder(.tint, lineWidth: 2) }
            .padding(10)
            .allowsHitTesting(false)
            .transition(.opacity)
    }
}
