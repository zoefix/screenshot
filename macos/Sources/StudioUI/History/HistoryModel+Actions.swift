import AppKit
import Export
import ScreenshotKit

/// How far something has come that takes longer than a moment.
nonisolated struct HistoryProgress: Equatable, Sendable {
    var done = 0
    let total: Int
}

extension HistoryModel {
    /// Set once the user does not want to be asked any more.
    static let asksBeforeDeleting = ScreenshotKit.PreferenceKey("history.asksBeforeDeleting", true)

    /// The captures that an action is about: the one that is shown large, or those that are selected.
    var targets: [CaptureEntry] { viewer.entry.map { [$0] } ?? selected }

    func canPerform(_ action: HistoryAction) -> Bool {
        action.amounts.contains(viewer.entry == nil ? selection.count : 1)
    }

    func perform(_ action: HistoryAction) {
        let entries = targets
        guard action.amounts.contains(entries.count) else { return NSSound.beep() }
        switch action {
        case .preview: if viewer.entry == nil { view() } else { endViewing() }
        case .edit: for entry in entries { studio.show(.editor(entry.id)) }
        case .copy: run { try await $0.copy(entries) }
        case .read where viewer.text.isLit: viewer.text.isLit = false
        case .read where viewer.entry != nil: run { await $0.readPicture() }
        case .read: run { try await $0.readText(of: entries) }
        // The resident app shows it in the middle of the screen, because only it gets to the keys of models.
        case .translate: for entry in entries { studio.send(.translateCapture(entry.id)) }
        case .save: run { try await $0.save(entries) }
        case .reveal: reveal(entries)
        case .stack: run { try await $0.combine(entries, isVertical: true) }
        case .line: run { try await $0.combine(entries, isVertical: false) }
        case .delete: askToDelete(entries)
        }
    }

    /// One after the other, in the order the user asked for it.
    private func run(_ work: @escaping @MainActor (HistoryModel) async throws -> Void) {
        let last = actions.last
        actions.append(Task {
            await last?.value
            do {
                try Task.checkCancellation()
                try await work(self)
            } catch is CancellationError {
                // That was the user.
            } catch {
                Log.studio.error("Captures were not finished: \(String(describing: error), privacy: .public)")
                failure = error as? HistoryFailure ?? .image
            }
            progress = nil
            actions.removeFirst()
        })
    }

    /// Stops what the progress is about and whatever waits for it. What is done already stays.
    func cancel() { for action in actions { action.cancel() } }

    var isBusy: Bool { !actions.isEmpty }

    /// Waits until everything the user has asked for is done.
    func finish() async {
        while let action = actions.first { await action.value }
    }

    // MARK: Finished images

    private var exporter: HistoryExporter { HistoryExporter(store: store) }
    private var saver: FileSaver { FileSaver(studio.preferences.store) }

    private func settings(for entry: CaptureEntry) -> ExportSettings {
        ExportSettings(studio.preferences.store, style: entry.style)
    }

    /// Does the same with each capture and shows how far it has come if there are several.
    private func each(
        _ entries: [CaptureEntry], _ work: @MainActor (CaptureEntry) async throws -> URL
    ) async throws -> [URL] {
        var files: [URL] = []
        for entry in entries {
            if entries.count > 1 { progress = HistoryProgress(done: files.count, total: entries.count) }
            try Task.checkCancellation()
            files.append(try await work(entry))
        }
        return files
    }

    /// A single image as such, for every app that takes images, and several as files, like the Finder does it.
    private func copy(_ entries: [CaptureEntry]) async throws {
        let board = studio.pasteboard
        if entries.count == 1 {
            let png = try await exporter.png(entries[0], settings(for: entries[0]))
            board.clearContents()
            board.setData(png, forType: .png)
        } else {
            let files = try await each(entries) { try await exporter.share($0, settings(for: $0), saver) }
            board.clearContents()
            board.writeObjects(files as [NSURL])
        }
        notice = HistoryNotice(text: L("thumbnail.copied"), symbol: "checkmark")
    }

    // MARK: Text

    func copyText(_ text: String) {
        studio.pasteboard.clearContents()
        studio.pasteboard.setString(text, forType: .string)
        notice = HistoryNotice(text: L("read.copied"), symbol: "text.viewfinder")
    }

    /// All text of the large picture is on the clipboard at once, and lights up, so that a part of it can be selected.
    private func readPicture() async {
        let reader = viewer.text
        reader.isLit = true
        let outcome = await viewer.readText()
        if outcome == .found, let text = reader.everything { return copyText(text) }
        reader.isLit = false
        if viewer.entry != nil { tell(outcome) }
    }

    private func readText(of entries: [CaptureEntry]) async throws {
        var texts: [String] = [], hasFailed = false
        for (index, entry) in entries.enumerated() {
            if entries.count > 1 { progress = HistoryProgress(done: index, total: entries.count) }
            try Task.checkCancellation()
            // What was found for the search is about the image as it was, also about what is covered by now.
            if let text = entry.text, !entry.hasMarks {
                texts.append(text)
                continue
            }
            let reader = PictureReader(studio.reader)
            let outcome = await reader.read { [store] in try StoredCapture(entry, in: store).finished() }
            if outcome == .found, let text = reader.everything { texts.append(text) }
            hasFailed = hasFailed || outcome == .failed
        }
        try Task.checkCancellation()
        if texts.isEmpty { tell(hasFailed ? .failed : .nothing) } else { copyText(texts.joined(separator: "\n\n")) }
    }

    private func tell(_ outcome: PictureReader.Outcome) {
        notice = HistoryNotice(
            text: L(outcome == .failed ? "read.failed" : "read.nothing"), symbol: outcome == .failed ? "exclamationmark.triangle" : "text.viewfinder")
    }

    private func save(_ entries: [CaptureEntry]) async throws {
        let saver = saver
        do {
            let files = try await each(entries) { try await exporter.save($0, settings(for: $0), saver) }
            let folder = saver.folder.lastPathComponent
            let several = L("history.saved", files.count.formatted(), folder)
            notice = HistoryNotice(
                text: files.count == 1 ? L("editor.saved", folder) : several, symbol: "checkmark", files: files)
        } catch is CancellationError {
            throw CancellationError()
        } catch {
            Log.studio.error("Captures were not saved: \(String(describing: error), privacy: .public)")
            throw HistoryFailure.saving(saver.folder.lastPathComponent)
        }
    }

    private func combine(_ entries: [CaptureEntry], isVertical: Bool) async throws {
        let preferences = studio.preferences, style = preferences[Key.outputStyle]
        let result = try await exporter.combine(
            entries, isVertical: isVertical, style: style, isTemporary: !preferences[Key.keepsHistory],
            ExportSettings(preferences.store, style: style))
        studio.show(.editor(result.id))
    }

    // MARK: Files

    /// The image alone may be shown as such. With marks the file next to it is the original, and nobody should hand on
    /// that one by mistake, so only the folder is shown.
    private func reveal(_ entries: [CaptureEntry]) {
        let files = entries.map { entry in
            let image = store.image(of: entry.id)
            return entries.count > 1 || entry.hasMarks ? image.deletingLastPathComponent() : image
        }
        NSWorkspace.shared.activateFileViewerSelecting(files)
    }

    /// Images from other apps open in the editor, by way of the resident app. False when there are none.
    func importImages(_ providers: [NSItemProvider]) -> Bool {
        guard !drag.isUnderway, !providers.isEmpty else { return false }
        for provider in providers.prefix(HistoryImport.mostAtOnce) {
            HistoryImport.take(provider) { [weak self] id in
                guard let self else { return }
                if let id { studio.send(.openImport(id)) } else { failure = .foreign }
            }
        }
        return true
    }

    // MARK: Deleting

    private func askToDelete(_ entries: [CaptureEntry]) {
        if studio.preferences[Self.asksBeforeDeleting] { doomed = entries } else { delete(entries) }
    }

    func delete(_ entries: [CaptureEntry]) {
        let ids = entries.map(\.id), store = store
        run { model in
            for id in ids { model.studio.close(.editor(id)) }
            let areGone = await Self.remove(ids, from: store)
            await model.forget(Set(ids))
            if !areGone { throw HistoryFailure.deleting }
            Announcement.say(L("access.history.deleted", ids.count))
        }
    }

    @concurrent
    private nonisolated static func remove(_ ids: [String], from store: CaptureStore) async -> Bool {
        do {
            try store.remove(ids)
            return true
        } catch {
            Log.studio.error("Captures were not deleted: \(String(describing: error), privacy: .public)")
            return false
        }
    }
}
