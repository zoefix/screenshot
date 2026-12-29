import AppKit
import ScreenshotKit
import SwiftUI

/// All captures that were found. Only those on screen exist as views, and only they have pictures.
struct HistoryGrid: NSViewRepresentable {
    let model: HistoryModel

    func makeCoordinator() -> HistoryGridController { HistoryGridController(model) }
    func makeNSView(context: Context) -> HistoryScrollView { context.coordinator.scrollView }
    func updateNSView(_ view: HistoryScrollView, context: Context) { context.coordinator.update() }
    static func dismantleNSView(_ view: HistoryScrollView, coordinator: HistoryGridController) { coordinator.release() }
}

final class HistoryGridController: NSObject {
    /// More changes at once than these would only be a flicker.
    private static let mostAnimated = 40

    let scrollView = HistoryScrollView()
    private let model: HistoryModel
    private let thumbnails: HistoryThumbnails
    private let grid = HistoryCollectionView()
    private var source: NSCollectionViewDiffableDataSource<Date, String>?
    /// Every item there is, on screen or waiting to be used again.
    private let items = NSHashTable<HistoryItem>.weakObjects()

    private var days: [HistoryDay] = []
    private var entries: [String: CaptureEntry] = [:]
    private var filter = HistoryFilter()
    private var revision = 0
    private var dates = HistoryDates()
    private var isViewing = false
    private var isFocused = false

    init(_ model: HistoryModel) {
        self.model = model
        thumbnails = HistoryThumbnails(model.store)
        super.init()
        buildGrid()
        let source = NSCollectionViewDiffableDataSource<Date, String>(collectionView: grid) { [weak self] _, path, id in
            self?.item(at: path, with: id)
        }
        source.supplementaryViewProvider = { [weak self] _, _, path in self?.header(at: path) }
        self.source = source
    }

    private func buildGrid() {
        grid.model = model
        grid.collectionViewLayout = HistoryLayout.make()
        grid.register(HistoryItem.self, forItemWithIdentifier: HistoryItem.identifier)
        grid.register(
            HistoryHeader.self, forSupplementaryViewOfKind: NSCollectionView.elementKindSectionHeader,
            withIdentifier: HistoryHeader.identifier)
        grid.isSelectable = true
        grid.allowsMultipleSelection = true
        grid.allowsEmptySelection = true
        grid.backgroundColors = [.clear]
        grid.delegate = self
        grid.setDraggingSourceOperationMask(.copy, forLocal: false)
        grid.setDraggingSourceOperationMask([], forLocal: true)
        grid.setAccessibilityLabel(L("studio.pane.history"))
        grid.onFocus = { [weak self] in self?.focusChanged(to: $0) }
        grid.onSelect = { [weak self] in self?.takeSelection() }
        grid.onScale = { [weak self] in self?.refresh() }
        grid.menuAt = { [weak self] in self?.menu(at: $0) }
        model.enterGrid = { [weak self] in self?.enter() }
        let twice = NSClickGestureRecognizer(target: self, action: #selector(clickedTwice))
        twice.numberOfClicksRequired = 2
        twice.delaysPrimaryMouseButtonEvents = false
        grid.addGestureRecognizer(twice)
        scrollView.documentView = grid
    }

    func release() {
        for item in items.allObjects { item.unload() }
        thumbnails.forgetAll()
        model.drag.cancel()
    }

    // MARK: Following the model

    /// Whatever is read here brings SwiftUI back when it changes.
    func update() {
        let new = model.days ?? [], selection = model.selection, isViewing = model.viewer.entry != nil
        let hasNewPictures = revision != model.revision
        revision = model.revision
        if hasNewPictures { dates = HistoryDates() }
        if new != days { show(new) }
        if hasNewPictures { refresh() }
        select(selection)
        if self.isViewing != isViewing {
            self.isViewing = isViewing
            if !isViewing { grid.window?.makeFirstResponder(grid) }
        }
    }

    private func show(_ new: [HistoryDay]) {
        let before = entries.count, wasEmpty = days.isEmpty, isSameSearch = filter == model.filter
        let isSameOrder = days.elementsEqual(new) { old, new in
            old.date == new.date && old.entries.map(\.id) == new.entries.map(\.id)
        }
        days = new
        filter = model.filter
        entries = [:]
        for day in new { for entry in day.entries { entries[entry.id] = entry } }
        guard !isSameOrder else { return }
        var snapshot = NSDiffableDataSourceSnapshot<Date, String>()
        for day in new {
            snapshot.appendSections([day.date])
            snapshot.appendItems(day.entries.map(\.id), toSection: day.date)
        }
        // A single capture that comes or goes may be seen doing so. The results of a search just change.
        let isGentle = isSameSearch && !wasEmpty && abs(entries.count - before) <= Self.mostAnimated
        let isCalm = NSWorkspace.shared.accessibilityDisplayShouldReduceMotion
        source?.apply(snapshot, animatingDifferences: isGentle && !isCalm && grid.window != nil)
        if wasEmpty || !isSameSearch { scrollView.scrollToTop() }
    }

    /// Fills what is there again: with new or sharper pictures, or with other names for the days.
    private func refresh() {
        for item in items.allObjects {
            if let entry = item.entry { fill(item, with: entry.id, loads: item.isOnScreen) }
        }
        let kind = NSCollectionView.elementKindSectionHeader
        for path in grid.indexPathsForVisibleSupplementaryElements(ofKind: kind) {
            let header = grid.supplementaryView(forElementKind: kind, at: path) as? HistoryHeader
            header?.title = title(of: path.section)
        }
    }

    private func header(at path: IndexPath) -> HistoryHeader? {
        let view = grid.makeSupplementaryView(
            ofKind: NSCollectionView.elementKindSectionHeader, withIdentifier: HistoryHeader.identifier, for: path)
        let header = view as? HistoryHeader
        header?.title = title(of: path.section)
        return header
    }

    private func title(of section: Int) -> String {
        days.indices.contains(section) ? dates.title(of: days[section].date) : ""
    }

    private func item(at path: IndexPath, with id: String) -> NSCollectionViewItem {
        let item = grid.makeItem(withIdentifier: HistoryItem.identifier, for: path)
        if let item = item as? HistoryItem { fill(item, with: id) }
        return item
    }

    private func fill(_ item: HistoryItem, with id: String, loads: Bool = true) {
        guard let entry = entries[id] else { return }
        items.add(item)
        item.isEmphasized = isFocused
        let scale = grid.window?.backingScaleFactor ?? 2, side = Int((HistoryCell.longestSide * scale).rounded(.up))
        item.show(entry, version: model.version(of: id), dates: dates, thumbnails, side: side)
        item.onAction = { [weak self] action in
            self?.model.select([id])
            self?.model.perform(action)
        }
        if loads { item.load() }
    }

    // MARK: Selection

    private func select(_ ids: Set<String>) {
        let paths = Set(ids.compactMap { source?.indexPath(for: $0) })
        guard paths != grid.selectionIndexPaths else { return }
        grid.selectionIndexPaths = paths
        // It was not chosen with the mouse, so it may be out of sight.
        guard paths.count == 1, let path = paths.first, let frame = grid.layoutAttributesForItem(at: path)?.frame
        else { return }
        grid.scrollToVisible(frame.insetBy(dx: 0, dy: -HistoryLayout.headerHeight))
    }

    private func takeSelection() {
        model.select(Set(grid.selectionIndexPaths.compactMap { source?.itemIdentifier(for: $0) }))
    }

    /// The keyboard goes on in the grid, for whoever is done with looking for something.
    private func enter() {
        grid.window?.makeFirstResponder(grid)
        if grid.selectionIndexPaths.isEmpty { grid.selectFirst() }
    }

    private func focusChanged(to isFocused: Bool) {
        self.isFocused = isFocused
        for item in items.allObjects { item.isEmphasized = isFocused }
    }

    // MARK: Opening

    @objc private func clickedTwice(_ recognizer: NSClickGestureRecognizer) {
        guard let path = grid.indexPathForItem(at: recognizer.location(in: grid)),
              let id = source?.itemIdentifier(for: path) else { return }
        model.select([id])
        model.perform(.preview)
    }

    /// Like in the Finder, the menu is about the capture under the pointer unless that is one of those selected.
    private func menu(at path: IndexPath) -> NSMenu? {
        guard let id = source?.itemIdentifier(for: path) else { return nil }
        if !model.selection.contains(id) {
            model.select([id])
            select([id])
        }
        return HistoryMenu.make(for: model)
    }
}

extension HistoryGridController: NSCollectionViewDelegate {
    func collectionView(_ grid: NSCollectionView, didSelectItemsAt paths: Set<IndexPath>) { takeSelection() }
    func collectionView(_ grid: NSCollectionView, didDeselectItemsAt paths: Set<IndexPath>) { takeSelection() }

    // MARK: Pictures

    func collectionView(
        _ grid: NSCollectionView, willDisplay item: NSCollectionViewItem, forRepresentedObjectAt path: IndexPath
    ) {
        (item as? HistoryItem)?.load()
    }

    func collectionView(
        _ grid: NSCollectionView, didEndDisplaying item: NSCollectionViewItem, forRepresentedObjectAt path: IndexPath
    ) {
        guard let item = item as? HistoryItem else { return }
        // It may be in use again already, for another capture.
        DispatchQueue.main.async { if !item.isOnScreen { item.unload() } }
    }

    // MARK: Dragging

    func collectionView(_ grid: NSCollectionView, canDragItemsAt paths: Set<IndexPath>, with event: NSEvent) -> Bool {
        paths.count <= HistoryAction.mostTogether
    }

    func collectionView(
        _ grid: NSCollectionView, pasteboardWriterForItemAt path: IndexPath
    ) -> (any NSPasteboardWriting)? {
        guard let id = source?.itemIdentifier(for: path), let entry = entries[id] else { return nil }
        return model.drag.file(for: entry, among: model.selected).map { $0 as NSURL }
    }

    func collectionView(
        _ grid: NSCollectionView, draggingSession session: NSDraggingSession, endedAt point: NSPoint,
        dragOperation operation: NSDragOperation
    ) {
        if operation.isEmpty { model.drag.cancel() } else { model.drag.letGo() }
    }
}
