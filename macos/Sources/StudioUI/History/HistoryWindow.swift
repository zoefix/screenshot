import AppKit
import Observation
import ScreenshotKit
import SwiftUI

/// The window of the history. Its title and its toolbar follow what is shown, and the menu bar reaches it here.
final class HistoryWindow: NSWindow {
    private static let size = CGSize(width: 980, height: 680)
    private static let minimumSize = CGSize(width: 640, height: 440)
    private static let frameName = "History"

    let model: HistoryModel
    private let bar: HistoryToolbar
    /// Says what the subtitle shows, once the user has stopped typing or selecting.
    private let settled = LateAnnouncement()
    private var said = (filter: HistoryFilter(), selected: 0)

    init(_ model: HistoryModel, _ content: some View) {
        self.model = model
        bar = HistoryToolbar(model)
        super.init(
            contentRect: CGRect(origin: .zero, size: Self.size),
            styleMask: [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView], backing: .buffered,
            defer: false)
        let host = NSHostingController(rootView: content)
        host.sizingOptions = []
        // The toolbar comes from here, and an empty one of SwiftUI would take its place.
        host.sceneBridgingOptions = []
        contentViewController = host
        toolbar = bar.toolbar
        toolbarStyle = .unified
        contentMinSize = Self.minimumSize
        behaveAsWorkplace()
        setContentSize(Self.size)
        if !setFrameUsingName(Self.frameName) { center() }
        setFrameAutosaveName(Self.frameName)
        follow()
    }

    private func follow() {
        withObservationTracking {
            bar.update()
            updateTitle()
            announce()
        } onChange: { [weak self] in
            Task { @MainActor [weak self] in self?.follow() }
        }
    }

    private func updateTitle() {
        let viewer = model.viewer
        guard let entry = viewer.entry else {
            title = L("studio.pane.history")
            subtitle = summary
            return
        }
        let pixels = viewer.picture?.pixels ?? CGSize(width: entry.width, height: entry.height)
        title = entry.name
        subtitle = "\(Int(pixels.width)) × \(Int(pixels.height)) · \(HistoryDates().moment(of: entry.date))"
    }

    /// How many captures there are, are found or are selected.
    private var summary: String {
        guard model.days != nil, model.count > 0 else { return "" }
        if model.selection.count > 1 { return L("history.selected", model.selection.count.formatted()) }
        if !model.filter.isEmpty {
            let found = model.shown.count
            return found == 0 ? "" : L("history.found", found.formatted())
        }
        return model.count == 1 ? L("history.count.one") : L("history.count", model.count.formatted())
    }

    private func announce() {
        let now = (filter: model.filter, selected: model.selection.count), before = said
        said = now
        if now.selected > 1, now.selected != before.selected {
            settled.say { [weak self] in self?.summary }
        } else if now.filter != before.filter, !now.filter.isEmpty {
            settled.say { [weak self] in
                guard let self else { return nil }
                return model.shown.isEmpty ? L("history.none") : summary
            }
        }
    }

    // MARK: Commands of the menu bar

    @objc func saveImage(_ sender: Any?) { model.perform(.save) }
    @objc func copyImage(_ sender: Any?) { model.perform(.copy) }
    @objc func copyText(_ sender: Any?) { model.perform(.read) }
    @objc func translateImage(_ sender: Any?) { model.perform(.translate) }
    @objc func find(_ sender: Any?) { bar.beginSearching() }

    override func validateMenuItem(_ item: NSMenuItem) -> Bool {
        switch item.action {
        case #selector(saveImage(_:)): return model.canPerform(.save)
        case #selector(copyImage(_:)): return model.canPerform(.copy)
        case #selector(copyText(_:)): return model.canPerform(.read)
        case #selector(translateImage(_:)): return model.canPerform(.translate)
        case #selector(find(_:)):
            item.title = L("history.find")
            return true
        default: return super.validateMenuItem(item)
        }
    }
}
