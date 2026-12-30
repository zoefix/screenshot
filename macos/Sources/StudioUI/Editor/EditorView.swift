import Export
import ScreenshotKit
import SwiftUI

/// A capture on a calm surface: the image as it will be, the tools right below it, its look at the side.
struct EditorView: View {
    static let size = CGSize(width: 1120, height: 780)
    static let minimumSize = CGSize(width: 820, height: 560)

    let model: EditorModel
    @Environment(Studio.self) private var studio
    @State private var notice: EditorNotice?
    @State private var failure: String?

    var body: some View {
        @Bindable var model = model
        content
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .frame(minWidth: Self.minimumSize.width - 264, minHeight: Self.minimumSize.height)
            .overlay(alignment: .top) { if let notice { EditorNoticeView(notice: notice) } }
            .glides(with: notice)
            .inspector(isPresented: $model.showsInspector) {
                EditorInspector(model: model).inspectorColumnWidth(264)
            }
            .toolbar { EditorToolbar(model: model, actions: EditorActions(copy: copy, save: save, share: share, translate: translate)) }
            .navigationTitle(model.entry.appName ?? L("editor.title"))
            .navigationSubtitle(subtitle)
            .task {
                model.onText = { show(EditorNotice(text: $0, symbol: "text.viewfinder")) }
                model.onTranslate = translate
                await model.load()
            }
            .alert(L("editor.save.failed"), isPresented: hasFailed, presenting: failure) { _ in
                Button(L("action.close")) {}
            } message: { Text($0) }
    }

    @ViewBuilder private var content: some View {
        switch model.phase {
        case .loading: ProgressView().controlSize(.large)
        case .failed:
            ContentUnavailableView {
                Label(L("editor.failed"), systemImage: "photo.badge.exclamationmark")
            } description: {
                Text(L("editor.failed.note"))
            }
        case .ready:
            EditorCanvas(model: model, look: studio.preferences.look(for: model.entry.style))
                .overlay(alignment: .bottom) { EditorPalette(model: model).padding(.bottom, 22) }
        }
    }

    private var subtitle: String {
        let pixels = model.phase == .ready ? model.pixels : CGSize(width: model.entry.width, height: model.entry.height)
        let date = model.entry.date.formatted(date: .abbreviated, time: .shortened)
        return "\(Int(pixels.width)) × \(Int(pixels.height)) · \(date)"
    }

    private var hasFailed: Binding<Bool> { Binding { failure != nil } set: { if !$0 { failure = nil } } }

    // MARK: Actions

    private func copy() {
        run {
            let png = try await model.png()
            NSPasteboard.general.clearContents()
            NSPasteboard.general.setData(png, forType: .png)
            show(EditorNotice(text: L("thumbnail.copied"), symbol: "checkmark"))
        }
    }

    private func save() {
        run {
            let file = try await model.saveFile()
            show(EditorNotice(text: L("editor.saved", file.deletingLastPathComponent().lastPathComponent), symbol: "checkmark", file: file))
        }
    }

    private func share() {
        run {
            let file = try await model.sharedFile()
            guard let view = NSApp.keyWindow?.contentView else { return }
            let anchor = CGRect(x: view.bounds.maxX - 200, y: view.isFlipped ? 0 : view.bounds.maxY - 1, width: 1, height: 1)
            NSSharingServicePicker(items: [file]).show(relativeTo: anchor, of: view, preferredEdge: .minY)
        }
    }

    /// The resident app does it with what is in the history. Whatever was covered a moment ago has to be covered there as well.
    private func translate() {
        Task {
            if await model.save() { studio.send(.translateCapture(model.entry.id)) } else { failure = L("translate.editor.failed") }
        }
    }

    private func run(_ work: @escaping () async throws -> Void) {
        Task {
            do {
                try await work()
            } catch {
                Log.studio.error("Image was not finished: \(String(describing: error), privacy: .public)")
                failure = L("editor.save.failed.note", FileSaver(studio.preferences.store).folder.lastPathComponent)
            }
        }
    }

    private func show(_ new: EditorNotice) {
        notice = new
        Task {
            try? await Task.sleep(for: .seconds(new.file == nil ? 1.4 : 3))
            if notice == new { notice = nil }
        }
    }
}

/// What the buttons of the toolbar do.
struct EditorActions {
    let copy: () -> Void
    let save: () -> Void
    let share: () -> Void
    let translate: () -> Void
}

/// Says that something worked, and goes away by itself.
struct EditorNotice: Equatable {
    let id = UUID()
    let text: String
    let symbol: String
    var file: URL?
}

struct EditorNoticeView: View {
    let notice: EditorNotice

    var body: some View {
        HStack(spacing: 8) {
            Label(notice.text, systemImage: notice.symbol).fontWeight(.medium)
            if let file = notice.file {
                Button(L("thumbnail.reveal")) { NSWorkspace.shared.activateFileViewerSelecting([file]) }.buttonStyle(.link)
            }
        }
        .padding(.horizontal, 16)
        .frame(height: 36)
        .glassEffect(.regular, in: .capsule)
        .padding(.top, 14)
        .transition(.move(edge: .top).combined(with: .opacity))
        .onAppear { AccessibilityNotification.Announcement(notice.text).post() }
    }
}
