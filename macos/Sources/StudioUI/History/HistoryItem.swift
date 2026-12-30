import AppKit
import ScreenshotKit

/// Keeps a cell of the grid filled with a capture. The picture is only there while the cell is on screen.
final class HistoryItem: NSCollectionViewItem {
    static let identifier = NSUserInterfaceItemIdentifier("capture")

    private let cell = HistoryCell()
    private var thumbnails: HistoryThumbnails?
    private(set) var entry: CaptureEntry?
    private var version = 0
    /// Of the longest side, in pixels.
    private var side = 0
    /// The version of the picture that is there, or will be soon.
    private var wantedVersion: Int?
    private var loading: Task<Void, Never>?

    override func loadView() { view = cell }

    override var isSelected: Bool { didSet { choose() } }
    override var highlightState: NSCollectionViewItem.HighlightState { didSet { choose() } }
    var isEmphasized: Bool {
        get { cell.isEmphasized }
        set { cell.isEmphasized = newValue }
    }

    /// What somebody who cannot see the capture can do with it.
    var onAction: ((HistoryAction) -> Void)? {
        get { cell.onAction }
        set { cell.onAction = newValue }
    }

    private func choose() {
        cell.isChosen = highlightState == .forSelection || (isSelected && highlightState != .forDeselection)
    }

    override func prepareForReuse() {
        super.prepareForReuse()
        unload()
        entry = nil
        onAction = nil
    }

    func show(
        _ entry: CaptureEntry, version: Int, dates: HistoryDates, _ thumbnails: HistoryThumbnails, side: Int
    ) {
        if entry.id != self.entry?.id { unload() }
        if side != self.side { wantedVersion = nil }
        self.entry = entry
        self.version = version
        self.thumbnails = thumbnails
        self.side = side
        cell.describe(entry, dates)
    }

    /// Gets the picture. Until another version of it is ready, the one before stays.
    func load() {
        guard let entry, let thumbnails, wantedVersion != version else { return }
        loading?.cancel()
        wantedVersion = version
        if let image = thumbnails.kept(entry.id, version: version, side: side) { return present(image) }
        loading = Task { [weak self, version, side] in
            let image = await thumbnails.load(entry, version: version, side: side)
            guard !Task.isCancelled, let self else { return }
            if let image { present(image) } else { cell.showNothing() }
        }
    }

    func unload() {
        loading?.cancel()
        loading = nil
        wantedVersion = nil
        cell.show(nil)
    }

    private func present(_ image: CGImage) {
        guard let entry else { return }
        // One that is smaller than asked for is as large as it gets, so it must not grow any more.
        let isReduced = max(image.width, image.height) >= side
        let pixelsPerPoint = CGFloat(max(entry.scale, 1))
        cell.show(image, factor: isReduced ? .greatestFiniteMagnitude : 1 / pixelsPerPoint)
    }

    var isOnScreen: Bool {
        guard let grid = view.superview, !view.isHiddenOrHasHiddenAncestor else { return false }
        return grid.visibleRect.intersects(view.frame)
    }

    /// Only the picture, without the caption and the plate behind it.
    override var draggingImageComponents: [NSDraggingImageComponent] {
        guard let (image, frame) = cell.dragged else { return super.draggingImageComponents }
        let component = NSDraggingImageComponent(key: .icon)
        component.contents = NSImage(cgImage: image, size: frame.size)
        component.frame = frame
        return [component]
    }
}
