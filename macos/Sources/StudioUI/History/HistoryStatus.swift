import AppKit
import ScreenshotKit
import SwiftUI

/// A few words at the top of the window: how far something has come, or that it is done.
struct HistoryStatus: View {
    let model: HistoryModel

    var body: some View {
        ZStack {
            if let progress = model.progress {
                HStack(spacing: 10) {
                    ProgressView(value: Double(progress.done), total: Double(progress.total))
                        .progressViewStyle(.circular)
                        .controlSize(.small)
                    Text(verbatim: "\(progress.done) / \(progress.total)").fontWeight(.medium).monospacedDigit()
                    Button(L("action.cancel")) { model.cancel() }.buttonStyle(.link)
                }
                .modifier(StatusCapsule())
                .accessibilityElement(children: .combine)
                .accessibilityLabel(L("access.progress", progress.done, progress.total))
            } else if let notice = model.notice {
                HStack(spacing: 8) {
                    Label(notice.text, systemImage: notice.symbol).fontWeight(.medium)
                    if !notice.files.isEmpty {
                        Button(L("thumbnail.reveal")) { NSWorkspace.shared.activateFileViewerSelecting(notice.files) }
                            .buttonStyle(.link)
                    }
                }
                .modifier(StatusCapsule())
                .task(id: notice.id) {
                    Announcement.say(notice.text)
                    guard (try? await Task.sleep(for: .seconds(notice.files.isEmpty ? 1.6 : 4))) != nil else { return }
                    model.notice = nil
                }
            }
        }
        .glides(with: model.notice)
        .glides(with: model.progress == nil)
    }
}

private struct StatusCapsule: ViewModifier {
    func body(content: Content) -> some View {
        content
            .padding(.horizontal, 16)
            .frame(height: 36)
            .glassEffect(.regular, in: .capsule)
            .padding(.top, 14)
            .transition(.move(edge: .top).combined(with: .opacity))
    }
}
