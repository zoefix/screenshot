import Export
import MovieKit
import ScreenshotKit
import SwiftUI

/// A recording on a calm surface: the movie, the part of it to keep, and at the side what becomes of it.
struct MovieView: View {
    static let size = CGSize(width: 1080, height: 720)
    static let minimumSize = CGSize(width: 780, height: 520)

    let model: MovieModel
    @State private var notice: EditorNotice?
    @State private var failure: String?
    @State private var showsInspector = true

    var body: some View {
        content
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .frame(minWidth: Self.minimumSize.width - 264, minHeight: Self.minimumSize.height)
            .overlay(alignment: .top) { if let notice { EditorNoticeView(notice: notice) } }
            .overlay { if let progress = model.progress { ExportProgress(progress: progress, cancel: model.cancel) } }
            .glides(with: notice)
            .glides(with: model.progress == nil)
            .inspector(isPresented: $showsInspector) { MovieInspector(model: model).inspectorColumnWidth(264) }
            .toolbar { toolbar }
            .navigationTitle(model.file.deletingPathExtension().lastPathComponent)
            .navigationSubtitle(subtitle)
            .task { await model.load() }
            .onDisappear { model.close() }
            .alert(L("movie.failed.export"), isPresented: Binding { failure != nil } set: { if !$0 { failure = nil } }, presenting: failure) { _ in
                Button(L("action.close")) {}
            } message: { Text($0) }
    }

    @ViewBuilder private var content: some View {
        switch model.phase {
        case .loading: ProgressView().controlSize(.large)
        case .failed:
            ContentUnavailableView {
                Label(L("movie.failed"), systemImage: "film")
            } description: {
                Text(L("movie.failed.note"))
            }
        case .ready:
            VStack(spacing: 16) {
                MovieStage(model: model).frame(maxWidth: .infinity, maxHeight: .infinity)
                if let crop = model.crop {
                    CropBar(crop: crop, scale: 1) { model.endCropping(applying: $0) }.frame(minHeight: TrimBar.height + 38)
                } else {
                    controls
                }
            }
            .padding(24)
            .glides(with: model.crop == nil)
        }
    }

    private var controls: some View {
        VStack(spacing: 10) {
            HStack {
                Button { model.togglePlaying() } label: {
                    Image(systemName: model.isPlaying ? "pause.fill" : "play.fill").font(.system(size: 13)).frame(width: 28, height: 28).contentShape(.circle)
                }
                .buttonStyle(.plain)
                .glassEffect(.regular.interactive(), in: .circle)
                .keyboardShortcut(.space, modifiers: [])
                .help(L(model.isPlaying ? "record.pause" : "movie.play") + " (␣)")
                .accessibilityLabel(L(model.isPlaying ? "record.pause" : "movie.play"))
                Text(verbatim: MovieTime.text(model.time)).monospacedDigit().fontWeight(.medium)
                Spacer()
                if !model.isWhole {
                    Button(L("movie.keepAll")) { model.keepEverything() }.buttonStyle(.link)
                }
                Text(L("movie.length", MovieTime.text(model.length))).monospacedDigit().foregroundStyle(.secondary)
            }
            TrimBar(model: model)
        }
        .background { stepKeys }
        .disabled(model.progress != nil)
    }

    /// Arrow keys go from picture to picture; I and O cut at the playhead, as in every editor for movies.
    private var stepKeys: some View {
        Group {
            Button("") { model.step(by: -1) }.keyboardShortcut(.leftArrow, modifiers: [])
            Button("") { model.step(by: 1) }.keyboardShortcut(.rightArrow, modifiers: [])
            Button("") { model.setStart(model.time) }.keyboardShortcut("i", modifiers: [])
            Button("") { model.setEnd(model.time) }.keyboardShortcut("o", modifiers: [])
        }
        .opacity(0)
        .accessibilityHidden(true)
    }

    private var subtitle: String {
        guard let summary = model.summary else { return "" }
        let size = model.estimate.map { ByteCountFormatter.string(fromByteCount: $0, countStyle: .file) } ?? "…"
        let full = model.fullSize, picture = summary.width > 0 ? "\(Int(Double(full.width) * model.share)) × \(Int(Double(full.height) * model.share)) · " : ""
        return "\(model.job.format.isSound ? "" : picture)\(model.isUnchanged ? "" : L("movie.about") + " ")\(size)"
    }

    @ToolbarContentBuilder private var toolbar: some ToolbarContent {
        let isIdle = model.phase == .ready && model.progress == nil && model.crop == nil
        ToolbarItem {
            Button { if model.crop == nil { model.beginCropping() } else { model.endCropping(applying: false) } } label: {
                Label(L("editor.crop"), systemImage: "crop")
            }
            .help(L("editor.crop") + " (⌘K)")
            .keyboardShortcut("k", modifiers: .command)
            .disabled(model.phase != .ready || model.progress != nil || model.job.format.isSound)
        }
        ToolbarSpacer(.fixed)
        ToolbarItemGroup {
            Button(action: share) { Label(L("editor.share"), systemImage: "square.and.arrow.up") }.help(L("editor.share")).disabled(!isIdle)
            Menu {
                Button(L("movie.save.new")) { save(replacing: false) }.keyboardShortcut("s")
                Button(L("movie.save.replace")) { save(replacing: true) }.disabled(model.isUnchanged)
            } label: {
                Label(L("action.save"), systemImage: "square.and.arrow.down")
            }
            .help(L("action.save") + " (⌘S)")
            .disabled(!isIdle)
        }
        ToolbarSpacer(.fixed)
        ToolbarItem {
            Button(action: copy) { Label(L("action.copy"), systemImage: "doc.on.doc").labelStyle(.titleAndIcon) }
                .buttonStyle(.glassProminent)
                .help(L("action.copy") + " (⌘C)")
                .keyboardShortcut("c")
                .disabled(!isIdle)
        }
        ToolbarSpacer(.fixed)
        ToolbarItem {
            Button { showsInspector.toggle() } label: { Label(L("editor.inspector"), systemImage: "sidebar.trailing") }.help(L("editor.inspector"))
        }
    }

    // MARK: Actions

    private func copy() {
        run {
            let file = try await model.share()
            NSPasteboard.general.clearContents()
            NSPasteboard.general.writeObjects([file as NSURL])
            show(EditorNotice(text: L("thumbnail.copied"), symbol: "checkmark"))
        }
    }

    private func save(replacing: Bool) {
        run {
            let file = replacing ? try await model.replace() : try await model.save()
            show(EditorNotice(text: L("editor.saved", file.deletingLastPathComponent().lastPathComponent), symbol: "checkmark", file: file))
        }
    }

    private func share() {
        run {
            let file = try await model.share()
            guard let view = NSApp.keyWindow?.contentView else { return }
            let anchor = CGRect(x: view.bounds.maxX - 200, y: view.isFlipped ? 0 : view.bounds.maxY - 1, width: 1, height: 1)
            NSSharingServicePicker(items: [file]).show(relativeTo: anchor, of: view, preferredEdge: .minY)
        }
    }

    private func run(_ work: @escaping () async throws -> Void) {
        Task {
            do {
                try await work()
            } catch is CancellationError {
                return
            } catch {
                Log.studio.error("Movie was not finished: \(String(describing: error), privacy: .public)")
                failure = error as? MovieError == .tooLarge ? L("movie.failed.tooLarge") : L("movie.failed.export.note")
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

private struct ExportProgress: View {
    let progress: Double
    let cancel: () -> Void

    var body: some View {
        VStack(spacing: 14) {
            ProgressView(value: progress).frame(width: 220)
            Text(L("movie.exporting", Int(progress * 100))).monospacedDigit()
            Button(L("action.cancel"), action: cancel).keyboardShortcut(.cancelAction)
        }
        .padding(28)
        .glassEffect(.regular, in: .rect(cornerRadius: 22))
        .transition(.opacity.combined(with: .scale(scale: 0.96)))
    }
}
