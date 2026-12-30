import AppKit
import Export
import ScreenshotKit

/// Every way that leads to a translation, and from there on to the clipboard, into a file, onto the screen or into the editor.
final class TranslationRoutes {
    private let desk: TranslationDesk
    private let delivery: ImageDelivery
    private let history: HistoryKeeper
    private let store: CaptureStore
    private let onFailure: (any Error) -> Void
    /// The bundle identifiers of the apps behind the thumbnails. The history only knows the names of apps.
    private var owners: [String: String] = [:]

    init(
        _ desk: TranslationDesk, delivery: ImageDelivery, history: HistoryKeeper, store: CaptureStore, pins: PinBoard,
        onFailure: @escaping (any Error) -> Void
    ) {
        self.desk = desk
        self.delivery = delivery
        self.history = history
        self.store = store
        self.onFailure = onFailure
        desk.outlets = TranslationController.Outlets(
            deliver: { [weak self] order, isNew, load in self?.deliver(order, isNew: isNew, load) },
            pin: { content, order in try pins.pin(content, apps: [order.bundleID].compactMap { $0 }, appName: order.appName) },
            edit: { [weak self] content, order in self?.edit(content, order) },
            openSettings: { StudioLink.show(.settings(.translation)) }, failed: onFailure)
    }

    // MARK: Ways in

    func open(_ selection: Selection, _ loader: ContentLoader) {
        let isDisplay = selection.displays.contains { $0.frame == selection.rect }
        let kind: CaptureEntry.Kind = selection.window != nil ? .window : isDisplay ? .display : .selection
        let details = TranslationDesk.Details(appName: selection.appName, kind: kind, style: selection.style)
        Task {
            do {
                try desk.open(try await loader.load(selection).finished(), apps: selection.apps, details: details)
            } catch {
                onFailure(error)
            }
        }
    }

    /// Right on top of the pin, which stays where it is.
    func open(_ pin: PinPanel) {
        open(pin.content, pin.apps, TranslationDesk.Details(appName: pin.appName), at: .over(Desktop.flipped(pin.frame)))
    }

    /// From a thumbnail: where the capture was taken.
    func open(_ capture: StoredCapture, at place: CGRect) throws {
        let entry = capture.entry
        try desk.open(capture.finished(), apps: apps(of: entry.id), details: TranslationDesk.Details(entry), at: .over(place))
    }

    /// From the history or the editor.
    func open(_ id: String) {
        Task {
            guard let entry = await history.stored(id), let capture = try? await StoredCapture.load(entry, in: store),
                  let content = try? capture.finished() else {
                return Toast.show(L("editor.failed"), symbol: "exclamationmark.triangle", seconds: 4)
            }
            let app = await AppDirectory.identifier(named: entry.appName)
            open(content, [app].compactMap { $0 }, TranslationDesk.Details(entry), at: .middle)
        }
    }

    /// From the clipboard, a file or another app.
    func open(_ image: ImageContent) { open(image, [], TranslationDesk.Details(kind: .imported), at: .middle) }

    private func open(_ content: ImageContent, _ apps: [String], _ details: TranslationDesk.Details, at spot: TranslationDesk.Spot) {
        do { try desk.open(content, apps: apps, details: details, at: spot) } catch { onFailure(error) }
    }

    // MARK: Ways out

    /// A translated picture goes the way of every other one, and into the history if it is not there yet.
    private func deliver(_ order: ImageDelivery.Order, isNew: Bool, _ load: @escaping @Sendable () async throws -> ImageContent) {
        delivery.deliver(order) { [weak self] in
            let content = try await load()
            if isNew { await self?.remember(content, order) }
            return content
        }
    }

    private func remember(_ content: ImageContent, _ order: ImageDelivery.Order) { history.forget(keep(content, order)) }

    private func edit(_ content: ImageContent, _ order: ImageDelivery.Order) {
        let id = keep(content, order)
        Task { await history.open(id) }
    }

    private func keep(_ content: ImageContent, _ order: ImageDelivery.Order) -> String {
        history.keep(content, marks: nil, style: order.style, kind: order.kind, appName: order.appName, bundleID: order.bundleID)
    }

    // MARK: Whose picture it is

    /// `app` is the bundle identifier. `forget` has to follow when the thumbnail of the capture is gone.
    func remember(_ id: String, of app: String?) { owners[id] = app }
    func forget(_ id: String) { owners[id] = nil }
    func apps(of id: String) -> [String] { [owners[id]].compactMap { $0 } }
}
