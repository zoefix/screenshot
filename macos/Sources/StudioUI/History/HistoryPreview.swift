import ScreenshotKit
import SwiftUI

/// One capture, as large as the window allows.
struct HistoryPreview: View {
    let model: HistoryModel

    var body: some View {
        let viewer = model.viewer
        HistoryCanvas(model: model)
            .background { Color(nsColor: .windowBackgroundColor).ignoresSafeArea() }
            .overlay {
                if viewer.hasFailed {
                    ContentUnavailableView {
                        Label(L("editor.failed"), systemImage: "photo.badge.exclamationmark")
                    } description: {
                        Text(L("history.preview.failed.note"))
                    }
                } else if viewer.entry != nil, viewer.picture == nil {
                    PatientSpinner()
                }
            }
            .task(id: viewer.request) { await viewer.load() }
            .task(id: viewer.textRequest) { await viewer.prepareText() }
    }
}

/// Shows up only if there is something to wait for. Most pictures are there before anybody could see it.
private struct PatientSpinner: View {
    @State private var isShown = false

    var body: some View {
        ProgressView()
            .controlSize(.large)
            .opacity(isShown ? 1 : 0)
            .task {
                guard (try? await Task.sleep(for: .milliseconds(400))) != nil else { return }
                isShown = true
            }
    }
}
