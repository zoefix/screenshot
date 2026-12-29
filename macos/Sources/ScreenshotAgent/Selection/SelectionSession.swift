import AppKit
import ScreenshotKit

/// One selection from the moment the screen freezes until the user decides or gives up.
final class SelectionSession {
    private enum Stage { case proposing, drawing, selected }

    private let preferences: Preferences
    private let displays: [Display]
    private var frames: [Frame]
    private let windows: [WindowInfo]
    private let finder: CandidateFinder
    private let findsElements: Bool
    private let panels: [SelectionPanel]
    /// Displays whose picture is still being taken.
    private var waiting: [SelectionPanel] = []
    private let chrome: SelectionChrome
    private let environment: CaptureEnvironment
    private var finish: ((Selection?) -> Void)?

    private var model: SelectionModel
    private var stage = Stage.proposing
    private var style: OutputStyle
    private var point: CGPoint
    private var pressPoint: CGPoint?
    private var found: (found: [Candidate], preferred: Int) = ([], 0)
    private var level = 0
    private var chosenWindow: WindowInfo?
    private var colorText: String?
    private var isRelocating = false

    init(
        environment: CaptureEnvironment, screens: [SelectionScreen], frames: [Frame], windows: [WindowInfo], preferences: Preferences,
        onlyWindows: Bool = false, onFinish: @escaping (Selection?) -> Void
    ) {
        self.preferences = preferences
        self.frames = frames
        self.windows = windows
        finish = onFinish
        displays = screens.map(\.display)
        style = preferences[Key.outputStyle]
        self.environment = environment
        point = environment.pointer()
        model = SelectionModel(bounds: displays.map(\.frame).reduce(.null) { $0.union($1) })
        finder = CandidateFinder(displays: displays, windows: windows)
        findsElements = preferences[Key.detectElements] && !onlyWindows
        chrome = SelectionChrome(style: style, showsHints: HintCounter.shouldShow(preferences))
        panels = screens.map { screen in
            let picture = frames.first { $0.display.id == screen.display.id }?.picture
            let view = SelectionView(display: screen.display, picture: picture)
            return SelectionPanel(content: view, frame: screen.windowFrame, isLive: picture == nil)
        }
        for panel in panels { panel.content.session = self }
        chrome.bar.onAction = { [weak self] action in
            switch action {
            case .copy: self?.complete(.copy)
            case .save: self?.complete(.save)
            case .cancel: self?.cancel()
            }
        }
        chrome.bar.onStyle = { [weak self] in self?.choose($0) }
    }

    var views: [SelectionView] { panels.map(\.content) }
    /// Every display has its picture and its overlay.
    var isComplete: Bool { waiting.isEmpty }

    /// Covers the displays there are pictures of, or all of them when the screen is not frozen.
    func begin() {
        let ready = frames.isEmpty ? panels : panels.filter { panel in frames.contains { $0.display.id == panel.content.display.id } }
        waiting = panels.filter { panel in !ready.contains { $0 === panel } }
        let active = ready.first { $0.content.display.frame.contains(point) } ?? ready.first
        for panel in ready { present(panel, isActive: panel === active) }
        propose()
        findElements(in: frames)
    }

    /// The pictures of the other displays, or nothing when there will be none.
    func add(_ more: [Frame]) {
        guard finish != nil else { return }
        frames += more
        for panel in waiting {
            if let frame = more.first(where: { $0.display.id == panel.content.display.id }) { panel.content.show(frame.picture) }
            present(panel, isActive: false)
        }
        waiting = []
        refresh()
        findElements(in: more)
    }

    private func present(_ panel: SelectionPanel, isActive: Bool) {
        environment.present(panel, isActive)
        panel.content.fadeIn()
    }

    private func findElements(in frames: [Frame]) {
        guard findsElements, !frames.isEmpty else { return }
        Task { [weak self, finder] in
            await finder.analyse(frames)
            guard let self, self.finish != nil, self.stage == .proposing else { return }
            self.propose()
        }
    }

    func cancel() { end(with: nil) }

    // MARK: Pointer

    func pointerMoved(_ event: NSEvent) {
        track()
        if stage == .proposing { propose() }
        updateCursor()
    }

    func pointerDown(_ event: NSEvent) {
        track()
        if stage == .selected {
            if event.clickCount == 2, model.rect?.contains(point) == true { return complete(.copy) }
            if model.beginAdjusting(at: point, reach: 12) {
                chrome.hideBar()
                return refresh()
            }
            restart()
        }
        pressPoint = point
    }

    func pointerDragged(_ event: NSEvent) {
        track()
        if let start = pressPoint, hypot(point.x - start.x, point.y - start.y) >= 3 {
            pressPoint = nil
            chosenWindow = nil
            model.beginDrawing(at: start)
            stage = .drawing
        }
        guard model.drag != nil else { return }
        model.continueDrag(to: point, modifiers(event.modifierFlags))
        refresh()
        updateCursor()
    }

    func pointerUp(_ event: NSEvent) {
        track()
        if pressPoint != nil {
            pressPoint = nil
            choose(currentCandidate)
        } else if model.drag != nil {
            settle()
        }
        updateCursor()
    }

    /// Back to choosing, or out when nothing is chosen yet.
    func stepBack() {
        guard stage != .proposing else { return cancel() }
        restart()
        propose()
    }

    func updateCursor() {
        let cursor: NSCursor = switch stage {
        case .proposing, .drawing: .crosshair
        case .selected: selectedCursor
        }
        cursor.set()
    }

    private var selectedCursor: NSCursor {
        if let view = view(at: point), chrome.contains(CGPoint(x: point.x - view.display.frame.minX, y: point.y - view.display.frame.minY), in: view) {
            return .arrow
        }
        if case .moving = model.drag { return .closedHand }
        if let handle = model.handle(at: point, reach: 12) { return .frameResize(position: handle.position, directions: .all) }
        return model.rect?.contains(point) == true ? .openHand : .crosshair
    }

    // MARK: Keyboard

    func keyPressed(_ event: NSEvent) -> Bool {
        let command = event.modifierFlags.contains(.command), shift = event.modifierFlags.contains(.shift)
        switch Int(event.keyCode) {
        case KeyCode.escape: cancel()
        case KeyCode.returnKey, KeyCode.enter: confirm()
        case KeyCode.tab: changeLevel(by: shift ? -1 : 1)
        case KeyCode.space: spacePressed(isRepeat: event.isARepeat)
        case KeyCode.left: arrow(-1, 0, command, shift)
        case KeyCode.right: arrow(1, 0, command, shift)
        case KeyCode.up: arrow(0, -1, command, shift)
        case KeyCode.down: arrow(0, 1, command, shift)
        default: return letter(event.charactersIgnoringModifiers?.lowercased(), command: command)
        }
        return true
    }

    func keyReleased(_ event: NSEvent) {
        if Int(event.keyCode) == KeyCode.space { isRelocating = false }
    }

    func modifiersChanged(_ event: NSEvent) {
        guard model.drag != nil else { return }
        model.continueDrag(to: point, modifiers(event.modifierFlags))
        refresh()
    }

    private func letter(_ letter: String?, command: Bool) -> Bool {
        switch (letter, stage) {
        case ("c", .selected): complete(.copy)
        case ("c", .proposing) where !command: copyColor()
        case ("s", .selected): complete(.save)
        case ("f", .selected) where !command: choose(style.next)
        default: return false
        }
        return true
    }

    private func confirm() {
        switch stage {
        case .selected: complete(.copy)
        case .drawing: settle()
        case .proposing:
            guard let display = displays.first(where: { $0.frame.contains(point) }) else { return }
            model.select(display.frame)
            stage = .selected
            complete(.copy)
        }
    }

    /// Holding Space moves an area while it is drawn. Without a mouse it starts drawing at the pointer.
    private func spacePressed(isRepeat: Bool) {
        guard !isRepeat else { return }
        switch stage {
        case .drawing: isRelocating = true
        case .proposing:
            model.beginDrawing(at: point)
            stage = .drawing
            refresh()
        case .selected: break
        }
    }

    private func arrow(_ dx: CGFloat, _ dy: CGFloat, _ command: Bool, _ shift: Bool) {
        let scale = displays.first { $0.frame.contains(point) }?.scale ?? 2
        let step = (shift ? 10 : 1) / scale
        guard stage == .selected else { return movePointer(dx * step, dy * step) }
        chosenWindow = nil
        if command {
            model.grow(dx: dx * step, dy: dy * step, step: 1 / scale)
        } else {
            model.nudge(dx: dx * step, dy: dy * step)
        }
        refresh()
    }

    private func movePointer(_ dx: CGFloat, _ dy: CGFloat) {
        let target = CGPoint(
            x: (point.x + dx).clamped(model.bounds.minX, model.bounds.maxX - 0.5),
            y: (point.y + dy).clamped(model.bounds.minY, model.bounds.maxY - 0.5))
        guard displays.contains(where: { $0.frame.contains(target) }) else { return }
        CGWarpMouseCursorPosition(target)
        // Otherwise the pointer sticks for a quarter of a second.
        CGAssociateMouseAndMouseCursorPosition(1)
        point = target
        if model.drag != nil { model.continueDrag(to: point) } else { propose() }
        refresh()
    }

    private func copyColor() {
        guard let colorText else { return }
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(colorText, forType: .string)
        end(with: nil)
        Toast.show(L("color.copied", colorText), symbol: "eyedropper")
    }

    // MARK: State

    private var currentCandidate: Candidate? {
        guard !found.found.isEmpty else { return nil }
        return found.found[(found.preferred + level).clamped(to: 0...(found.found.count - 1))]
    }

    private func propose() {
        let before = found.found.indices.contains(found.preferred) ? found.found[found.preferred].rect : nil
        found = finder.candidates(at: point)
        let after = found.found.indices.contains(found.preferred) ? found.found[found.preferred].rect : nil
        if before != after { level = 0 }
        refresh()
    }

    private func changeLevel(by step: Int) {
        guard stage == .proposing, !found.found.isEmpty else { return }
        level = (found.preferred + level + step).clamped(to: 0...(found.found.count - 1)) - found.preferred
        refresh()
    }

    private func choose(_ candidate: Candidate?) {
        guard let candidate else { return }
        model.select(candidate.rect)
        if case .window(let window) = candidate.kind { chosenWindow = window }
        settle()
    }

    private func choose(_ style: OutputStyle) {
        self.style = style
        chrome.bar.show(style)
        refresh()
    }

    private func settle() {
        let original = chosenWindow.map { $0.frame.intersection(model.bounds) }
        model.endDrag()
        if let original, model.rect != original { chosenWindow = nil }
        stage = model.isEmpty ? .proposing : .selected
        isRelocating = false
        refresh()
        if stage == .selected, let size = outputPixels {
            NSAccessibility.post(element: NSApp as Any, notification: .announcementRequested, userInfo: [
                .announcement: L("selection.announce", Int(size.width), Int(size.height)), .priority: NSAccessibilityPriorityLevel.high.rawValue,
            ])
        }
    }

    private func restart() {
        model.clear()
        chosenWindow = nil
        stage = .proposing
        level = 0
        chrome.hideBar()
    }

    private func complete(_ action: Selection.Action) {
        guard let rect = model.rect, !model.isEmpty else { return }
        HintCounter.count(preferences)
        let center = CGPoint(x: rect.midX, y: rect.midY)
        end(with: Selection(
            rect: rect, window: chosenWindow, frames: frames.filter { $0.display.frame.intersects(rect) },
            displays: displays.filter { $0.frame.intersects(rect) }, style: style, action: action,
            appName: chosenWindow?.appName ?? windows.first { $0.frame.contains(center) }?.appName))
    }

    private func end(with selection: Selection?) {
        guard let finish else { return }
        self.finish = nil
        chrome.release()
        for panel in panels {
            panel.orderOut(nil)
            panel.content.release()
            panel.contentView = nil
            panel.close()
        }
        NSCursor.arrow.set()
        finish(selection)
    }

    // MARK: Drawing

    private func refresh() {
        guard finish != nil else { return }
        let isCandidate = stage == .proposing
        let rect = isCandidate ? currentCandidate?.rect : model.rect
        var appearance = SelectionView.Appearance(rect: rect, hasHandles: stage == .selected, isCandidate: isCandidate)
        if stage == .selected, let rect {
            appearance.cornerRadius = cornerRadius(for: rect)
        } else if case .window = currentCandidate?.kind, isCandidate {
            // Nobody tells how round a window is. This is right for most of them.
            appearance.cornerRadius = OutputLook.systemCornerRadius
        }
        for view in views { view.update(appearance) }

        showLoupe()
        guard !isCandidate, let rect, let view = mainView(for: rect), let pixels = outputPixels else {
            chrome.hideSize()
            return chrome.hideBar()
        }
        let area = view.local(rect).intersection(view.bounds)
        chrome.showSize(pixels, around: area, in: view)
        if stage == .selected, model.drag == nil { chrome.showBar(around: area, in: view) } else { chrome.hideBar() }
    }

    private func showLoupe() {
        let isUseful = stage != .selected || { if case .resizing = model.drag { true } else { false } }()
        guard isUseful, let view = view(at: point), let frame = frames.first(where: { $0.display.id == view.display.id }) else {
            return chrome.hideLoupe()
        }
        colorText = chrome.showLoupe(frame, at: point, in: view, notation: preferences[Key.colorFormat])
    }

    /// The selection shows the corners the finished image will have.
    private func cornerRadius(for rect: CGRect) -> CGFloat {
        guard style != .plain else { return 0 }
        let radius = preferences[Key.followSystemCorners] ? OutputLook.systemCornerRadius : preferences[Key.cornerRadius]
        return OutputLook(cornerRadius: radius).cornerRadius(forContent: rect.size)
    }

    private var outputPixels: CGSize? {
        guard let rect = model.rect else { return nil }
        let scale = displays.filter { $0.frame.intersects(rect) }.map(\.scale).max() ?? 2
        return CGSize(width: (rect.width * scale).rounded(), height: (rect.height * scale).rounded())
    }

    private func view(at point: CGPoint) -> SelectionView? { views.first { $0.display.frame.contains(point) } }

    private func mainView(for rect: CGRect) -> SelectionView? {
        views.max { area($0.display.frame.intersection(rect)) < area($1.display.frame.intersection(rect)) }
    }

    private func area(_ rect: CGRect) -> CGFloat { rect.isNull ? 0 : rect.width * rect.height }

    private func track() {
        let raw = environment.pointer()
        let inside = CGPoint(x: raw.x.clamped(model.bounds.minX, model.bounds.maxX), y: raw.y.clamped(model.bounds.minY, model.bounds.maxY))
        point = (displays.first { $0.frame.contains(inside) })?.snapped(inside) ?? inside
    }

    private func modifiers(_ flags: NSEvent.ModifierFlags) -> SelectionModel.Modifiers {
        var result = SelectionModel.Modifiers()
        if flags.contains(.shift) { result.insert(.proportional) }
        if flags.contains(.option) { result.insert(.fromCenter) }
        if isRelocating { result.insert(.relocating) }
        return result
    }
}

private extension SelectionModel.Handle {
    var position: NSCursor.FrameResizePosition {
        switch self {
        case .topLeft: .topLeft
        case .top: .top
        case .topRight: .topRight
        case .right: .right
        case .bottomRight: .bottomRight
        case .bottom: .bottom
        case .bottomLeft: .bottomLeft
        case .left: .left
        }
    }
}

extension OutputStyle {
    var next: OutputStyle {
        let all = OutputStyle.allCases
        return all[(all.firstIndex(of: self)! + 1) % all.count]
    }
}

/// The key hints disappear once the user has made a few captures.
enum HintCounter {
    private static let key = PreferenceKey("selection.hintsShown", 0)
    private static let limit = 3

    static func shouldShow(_ preferences: Preferences) -> Bool { preferences[key] < limit }
    static func count(_ preferences: Preferences) { if shouldShow(preferences) { preferences[key] += 1 } }
}

enum KeyCode {
    static let returnKey = 36, enter = 76, tab = 48, space = 49, escape = 53
    static let left = 123, right = 124, down = 125, up = 126
}
