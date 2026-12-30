import ScreenshotKit
import SwiftUI

/// Asks before captures are deleted, and tells what did not work.
struct HistoryAlerts: ViewModifier {
    let model: HistoryModel
    @State private var isLastQuestion = false

    func body(content: Content) -> some View {
        content
            .alert(question, isPresented: isAsking, presenting: model.doomed) { entries in
                Button(L("history.delete"), role: .destructive) {
                    if isLastQuestion { model.studio.preferences[HistoryModel.asksBeforeDeleting] = false }
                    model.delete(entries)
                }
                .keyboardShortcut(.defaultAction)
                Button(L("action.cancel"), role: .cancel) { isLastQuestion = false }
            } message: { _ in
                Text(L("history.delete.note"))
            }
            .dialogSuppressionToggle(Text(L("history.delete.quietly")), isSuppressed: $isLastQuestion)
            .background {
                Color.clear.alert(
                    model.failure?.title ?? "", isPresented: hasFailed, presenting: model.failure
                ) { _ in
                    Button(L("action.close")) {}
                } message: { Text($0.note) }
            }
    }

    private var question: String {
        let count = model.doomed?.count ?? 0
        return count > 1 ? L("history.delete.many", count.formatted()) : L("history.delete.one")
    }

    private var isAsking: Binding<Bool> { Binding { model.doomed != nil } set: { if !$0 { model.doomed = nil } } }
    private var hasFailed: Binding<Bool> { Binding { model.failure != nil } set: { if !$0 { model.failure = nil } } }
}
