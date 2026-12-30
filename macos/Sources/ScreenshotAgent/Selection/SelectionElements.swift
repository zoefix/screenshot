import AppKit
import ScreenshotKit

/// What VoiceOver finds on a display while something is selected: first the windows on it, any of which can be taken at once, and then the
/// area.
final class SelectionElements {
    private unowned let view: SelectionView
    /// Kept for as long as they are of use, or VoiceOver would lose its place among them.
    private var windows: [CGWindowID: DrawnElement] = [:]
    private lazy var display = element(.button, place: { $0.local($0.display.frame) }, onPress: { $0.session?.take($0.display) })
    private lazy var area = element(.layoutItem, place: { view in view.session?.model.rect.map(view.local) ?? .zero })

    init(_ view: SelectionView) { self.view = view }

    func all(in session: SelectionSession) -> [DrawnElement] {
        switch session.stage {
        case .proposing: return VisibleWindows.inside(view.display.frame, of: session.windows).map { element(of: $0) } + [wholeDisplay]
        case .drawing: return []
        case .selected:
            guard let rect = session.model.rect, rect.intersects(view.display.frame), let size = session.outputPixels else { return [] }
            area.setAccessibilityLabel(L("history.kind.selection"))
            area.setAccessibilityValue(size.spokenText)
            area.setAccessibilityHelp(L("access.area.help"))
            return [area]
        }
    }

    private var wholeDisplay: DrawnElement {
        display.setAccessibilityLabel(L("history.kind.display"))
        display.setAccessibilityValue(pixels(of: view.display.frame).spokenText)
        return display
    }

    private func element(of window: WindowInfo) -> DrawnElement {
        let element = windows[window.id] ?? element(
            .button, place: { $0.local(window.frame).intersection($0.bounds) }, onPress: { $0.session?.take(window) })
        windows[window.id] = element
        element.setAccessibilityLabel(window.appName ?? L("history.kind.window"))
        element.setAccessibilityValue(pixels(of: window.frame.intersection(view.display.frame)).spokenText)
        return element
    }

    private func pixels(of rect: CGRect) -> CGSize { view.display.pixels(of: rect).size }

    /// `place` is in points of the view.
    private func element(
        _ role: NSAccessibility.Role, place: @escaping @MainActor (SelectionView) -> CGRect,
        onPress: (@MainActor (SelectionView) -> Void)? = nil
    ) -> DrawnElement {
        var press: (@MainActor () -> Void)?
        if let onPress { press = { [weak view] in if let view { onPress(view) } } }
        let area: @MainActor () -> CGRect = { [weak view] in
            guard let view else { return .zero }
            return view.placeOnScreen(place(view))
        }
        let element = DrawnElement(role, place: area, onPress: press)
        element.setAccessibilityParent(view)
        return element
    }
}

extension CGSize {
    /// In pixels.
    var spokenText: String { L("access.size", Int(width), Int(height)) }
}
