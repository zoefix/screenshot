import AppKit
import Canvas
import ScreenshotCore
import ScreenshotKit

/// One selection from the moment the screen freezes until the user decides or gives up.
final class SelectionSession {
    enum Stage { case proposing, drawing, selected }

    enum Purpose {
        case image
        /// An image of a whole window.
        case window
        // For these the area is all there is to choose, without any tools.
        /// The text in it.
        case text
        /// The same text in another language.
        case translation
        /// Everything that happens in it.
        case recording

        var decision: Selection.Action? {
            switch self {
            case .image, .window: nil
            case .text: .read
            case .translation: .translate
            case .recording: .record
            }
        }
    }

    let preferences: Preferences
    let displays: [Display]
    let windows: [WindowInfo]
    /// What was in front of those when the screen froze.
    let overlays: [WindowInfo]
    let chrome: SelectionChrome
    private(set) var purpose: Purpose
    /// Called when this turns out to be about text, in whatever language.
    var onText: (() -> Void)?
    private(set) var frames: [Frame]
    private let finder: CandidateFinder
    private let findsElements: Bool
    private let panels: [SelectionPanel]
    /// Displays whose picture is still being taken.
    private var waiting: [SelectionPanel] = []
    private let environment: CaptureEnvironment
    /// Takes pictures of the displays, for drawing on a screen that was not frozen.
    private let freeze: () async throws -> [Frame]
    private var finish: ((Selection?) -> Void)?

    var model: AreaModel
    var stage = Stage.proposing
    var style: OutputStyle
    var point: CGPoint
    var isRelocating = false
    /// Drawing has begun with the space bar, so there is no mouse button that somebody will let go.
    var isDrawnByKeys = false
    var isPickingColor = false
    var isMeasuring = false
    /// The key that shows all keys, while it is held down.
    var helpKey: UInt16?
    /// Areas selected before the current one, in the order they were drawn.
    private(set) var others: [CGRect] = []
    /// What C copies while nothing is selected: the color under the pointer or what the ruler shows.
    var readout: String?
    /// Says what the keyboard has led to, once it rests.
    let settled = LateAnnouncement()
    private(set) var marks: SelectionMarks?
    private var pressPoint: CGPoint?
    private var isMarkPressed = false
    private let secrets: SecretFinder
    private var search: Task<Void, Never>?
    /// Escape has said that it would throw the marks away.
    private var hasWarned = false
    private var found: (found: [Candidate], preferred: Int) = ([], 0)
    private var level = 0
    private var chosenWindow: WindowInfo?

    init(
        environment: CaptureEnvironment, screens: [SelectionScreen], frames: [Frame], windows: [WindowInfo], overlays: [WindowInfo] = [],
        preferences: Preferences, purpose: Purpose = .image, secrets: SecretFinder = SecretFinder(),
        freeze: @escaping () async throws -> [Frame] = { [] }, onFinish: @escaping (Selection?) -> Void
    ) {
        self.preferences = preferences
        self.frames = frames
        self.windows = windows
        self.overlays = overlays
        self.freeze = freeze
        self.secrets = secrets
        self.purpose = purpose
        finish = onFinish
        displays = screens.map(\.display)
        style = preferences[Key.outputStyle]
        self.environment = environment
        point = environment.pointer()
        model = AreaModel(bounds: displays.map(\.frame).reduce(.null) { $0.union($1) })
        finder = CandidateFinder(displays: displays, windows: windows)
        findsElements = preferences[Key.detectElements] && purpose != .window
        chrome = SelectionChrome(
            actions: [.read, .translate, .pin, .scroll, .record, .edit, .save, .cancel], showsHints: HintCounter.shouldShow(preferences))
        panels = screens.map { screen in
            let picture = frames.first { $0.display.id == screen.display.id }?.picture
            let view = SelectionView(display: screen.display, picture: picture)
            return SelectionPanel(content: view, frame: screen.windowFrame, isLive: picture == nil)
        }
        for panel in panels { panel.content.session = self }
        chrome.bar.onAction = { [weak self] in self?.perform($0) }
        chrome.bar.onTool = { [weak self] in self?.choose($0) }
        chrome.badge.onStyle = { [weak self] in self?.changeStyle() }
        chrome.badge.onSize = { [weak self] in self?.resize(to: $0) }
        chrome.options.onChoose = { [weak self] in self?.marks?.controller.apply($0, $1) }
        chrome.options.onFind = { [weak self] in self?.coverSecrets() }
    }

    var views: [SelectionView] { panels.map(\.content) }
    var isOver: Bool { finish == nil }
    /// Every display has its picture and its overlay.
    var isComplete: Bool { waiting.isEmpty }

    /// Covers the displays there are pictures of, or all of them when the screen is not frozen.
    func begin() {
        let ready = frames.isEmpty ? panels : panels.filter { panel in frames.contains { $0.display.id == panel.content.display.id } }
        waiting = panels.filter { panel in !ready.contains { $0 === panel } }
        let active = ready.first { $0.content.display.frame.contains(point) } ?? ready.first
        for panel in ready { present(panel, isActive: panel === active) }
        propose()
        if purpose.decision != nil { Announcement.say(purpose.hint) }
        findElements(in: frames)
    }

    /// The pictures of the other displays, or nothing when there will be none.
    func add(_ more: [Frame]) {
        guard !isOver else { return }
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
            guard let self, !self.isOver, self.stage == .proposing else { return }
            self.propose()
        }
    }

    func cancel() { end(with: nil) }

    // MARK: Pointer

    func pointerMoved(_ event: NSEvent) {
        track()
        if stage == .proposing { propose() } else if isPickingColor { refresh() }
        updateCursor()
    }

    func pointerDown(_ event: NSEvent) {
        track()
        isMeasuring = false
        if stage == .selected, isHandledInSelection(clicks: event.clickCount, adds: event.modifierFlags.contains(.shift)) { return updateCursor() }
        pressPoint = point
    }

    func pointerDragged(_ event: NSEvent) {
        track()
        let modifiers = modifiers(event.modifierFlags)
        if isMarkPressed {
            return marks?.controller.pointerDragged(
                to: point, proportional: modifiers.contains(.proportional), fromCenter: modifiers.contains(.fromCenter)) ?? ()
        }
        if let start = pressPoint, hypot(point.x - start.x, point.y - start.y) >= 3 {
            pressPoint = nil
            chosenWindow = nil
            model.beginDrawing(at: start)
            stage = .drawing
            isDrawnByKeys = false
        }
        guard model.drag != nil else { return }
        model.continueDrag(to: point, modifiers)
        refresh()
        updateCursor()
    }

    func pointerUp(_ event: NSEvent) {
        track()
        if isMarkPressed {
            isMarkPressed = false
            marks?.controller.pointerUp()
        } else if pressPoint != nil {
            pressPoint = nil
            choose(currentCandidate)
        } else if model.drag != nil {
            settle()
        }
        updateCursor()
    }

    /// Returns false when the press begins a new selection.
    private func isHandledInSelection(clicks: Int, adds: Bool) -> Bool {
        if isPickingColor {
            pickColor()
            return true
        }
        if marks?.isTyping == true {
            marks?.endTyping()
            return true
        }
        let isInside = model.rect?.contains(point) == true, isMarking = marks?.isInUse == true
        let isOnHandle = model.handle(at: point, reach: 12, onlyDots: isMarking) != nil
        if isInside, !isOnHandle, marks?.controller.pointerDown(at: point, clicks: clicks) == true {
            isMarkPressed = marks?.controller.isPressed == true
            return true
        }
        if clicks == 2, isInside {
            complete(.copy)
            return true
        }
        if adds, !isInside, !isOnHandle, let rect = model.rect {
            others.append(rect)
            leaveSelection()
            return false
        }
        if model.beginAdjusting(at: point, reach: 12) {
            chrome.hideBar()
            refresh()
            return true
        }
        // A stray click must not throw away what has been drawn.
        guard !isMarking else { return true }
        restart()
        return false
    }

    /// One step back: first what is chosen, then the selection, and out when there is none.
    func stepBack() {
        if isPickingColor || marks?.controller.perform(.deselect) == true {
            isPickingColor = false
            return refresh()
        }
        if isMeasuring {
            isMeasuring = false
            return refresh()
        }
        if stage == .proposing, let last = others.popLast() {
            model.select(last)
            return settle()
        }
        guard stage != .proposing else { return cancel() }
        guard mayLoseMarks() else { return }
        restart()
        propose()
    }

    /// Asks once: the first press only warns, the second one does it.
    func mayLoseMarks() -> Bool {
        guard marks?.isEmpty == false, !hasWarned else { return true }
        hasWarned = true
        chrome.say(L("selection.discard"), key: "esc")
        return false
    }

    // MARK: Marks

    /// Chooses a tool, or puts it away when it was chosen already.
    func choose(_ tool: MarkTool) {
        // The marks need every picture there will be.
        guard stage == .selected, model.drag == nil, isComplete else { return }
        if frames.isEmpty { return freezeFirst(for: tool) }
        if marks == nil {
            let new = SelectionMarks(views: views, frames: frames, preferences: preferences)
            new.controller.onChange = { [weak self] in self?.marksChanged() }
            marks = new
        }
        marks?.endTyping()
        isPickingColor = false
        marks?.controller.choose(tool)
        refresh()
    }

    private func freezeFirst(for tool: MarkTool) {
        Task { [weak self, freeze] in
            guard let taken = try? await freeze(), let self, !self.isOver, self.frames.isEmpty, !taken.isEmpty else { return NSSound.beep() }
            self.frames = taken
            for view in self.views {
                if let frame = taken.first(where: { $0.display.id == view.display.id }) { view.show(frame.picture) }
            }
            self.choose(tool)
        }
    }

    private func marksChanged() {
        hasWarned = false
        chrome.dropMessage()
        marks?.refresh()
        if stage == .selected, model.drag == nil, !isMarkPressed { refresh() }
    }

    /// Covers whatever looks like an address, a number or a key. It may miss some, so the user is asked to look again.
    func coverSecrets() {
        guard search == nil, stage == .selected, let rect = model.rect, marks != nil else { return }
        chrome.say(L("secrets.busy"))
        search = Task { [weak self, secrets, frames] in
            let places = try? await secrets.places(in: rect, of: frames)
            guard let self, !self.isOver, !Task.isCancelled else { return }
            self.search = nil
            if let places { self.marks?.controller.cover(places) }
            self.chrome.say(places.map { $0.isEmpty ? L("secrets.none") : L("secrets.done", $0.count) } ?? L("read.failed"))
        }
    }

    func pickColor() {
        isPickingColor = false
        if let color = pixelColor(at: point) { marks?.controller.apply(color: color) }
        if let readout { Announcement.say(readout) }
        refresh()
    }

    // MARK: State

    var currentCandidate: Candidate? {
        guard !found.found.isEmpty else { return nil }
        return found.found[(found.preferred + level).clamped(to: 0...(found.found.count - 1))]
    }

    func propose() {
        let before = found.found.indices.contains(found.preferred) ? found.found[found.preferred].rect : nil
        found = finder.candidates(at: point)
        let after = found.found.indices.contains(found.preferred) ? found.found[found.preferred].rect : nil
        if before != after { level = 0 }
        refresh()
    }

    func changeLevel(by step: Int) {
        guard stage == .proposing, !found.found.isEmpty else { return }
        level = (found.preferred + level + step).clamped(to: 0...(found.found.count - 1)) - found.preferred
        refresh()
    }

    /// What a click would do.
    func takeCandidate() { choose(currentCandidate) }

    func take(_ window: WindowInfo) { take(Candidate(rect: window.frame.intersection(model.bounds), kind: .window(window))) }
    func take(_ display: Display) { take(Candidate(rect: display.frame, kind: .display)) }

    /// Something that VoiceOver has found, wherever the pointer is.
    private func take(_ candidate: Candidate) { if stage == .proposing { choose(candidate) } }

    private func choose(_ candidate: Candidate?) {
        guard let candidate else { return }
        model.select(candidate.rect)
        if case .window(let window) = candidate.kind { chosenWindow = window }
        settle()
    }

    /// Something else instead of an image, or an image again the second time.
    func changePurpose(to wanted: Purpose) {
        guard stage == .proposing else { return }
        purpose = purpose == wanted ? .image : wanted
        isMeasuring = false
        chrome.hideNote()
        if purpose == .text || purpose == .translation { onText?() }
        refresh()
        Announcement.say(purpose.hint)
    }

    func changeStyle() {
        style = style.next
        refresh()
        Announcement.say(style.name)
    }

    func settle() {
        let original = chosenWindow.map { $0.frame.intersection(model.bounds) }
        model.endDrag()
        if let original, model.rect != original { chosenWindow = nil }
        stage = model.isEmpty ? .proposing : .selected
        isRelocating = false
        isDrawnByKeys = false
        if stage == .selected, let decision = purpose.decision { return complete(decision) }
        refresh()
        settled.cancel()
        if let words = selectedText { Announcement.say(words) }
        for view in views { NSAccessibility.post(element: view, notification: .layoutChanged) }
    }

    /// Moving or resizing with the keyboard makes an area out of a window.
    func leaveWindow() { chosenWindow = nil }

    private func restart() {
        others = []
        search?.cancel()
        search = nil
        marks?.release()
        marks = nil
        hasWarned = false
        leaveSelection()
    }

    private func leaveSelection() {
        model.clear()
        chosenWindow = nil
        stage = .proposing
        level = 0
        chrome.hideBar()
    }

    /// Follows a size that was typed.
    private func resize(to input: SizeInput) {
        guard let rect = model.rect else { return }
        let scale = displays.first { $0.frame.contains(rect.origin) }?.scale ?? 2
        let size = input.size(for: rect.size, scale: scale), bounds = model.bounds
        leaveWindow()
        model.select(CGRect(
            x: rect.minX.clamped(bounds.minX, bounds.maxX - size.width), y: rect.minY.clamped(bounds.minY, bounds.maxY - size.height),
            width: size.width, height: size.height))
        refresh()
        if let words = selectedText { Announcement.say(words) }
    }

    func perform(_ action: SelectionBar.Action) {
        switch action {
        case .copy: complete(.copy)
        case .save: complete(.save)
        case .pin: complete(.pin)
        case .read: complete(.read)
        case .translate: complete(.translate)
        case .scroll: complete(.scroll)
        case .record: complete(.record)
        case .edit: complete(.edit)
        case .cancel: cancel()
        case .undo: _ = marks?.controller.perform(.undo)
        case .pickColor:
            guard marks?.controller.style != nil else { return }
            isPickingColor.toggle()
            if isPickingColor { Announcement.say(action.name) }
            refresh()
            updateCursor()
        }
    }

    func complete(_ action: Selection.Action) {
        guard let rect = model.rect, !model.isEmpty else { return }
        marks?.endTyping()
        if purpose.decision == nil { HintCounter.count(preferences) }
        let center = CGPoint(x: rect.midX, y: rect.midY)
        let owner = chosenWindow ?? windows.first { $0.frame.contains(center) }
        let drawn = marks.flatMap { $0.isEmpty ? nil : $0.controller.document }
        let touches: (Display) -> Bool = { display in ([rect] + self.others).contains { display.frame.intersects($0) } }
        end(with: Selection(
            rect: rect, others: others, window: chosenWindow, frames: frames.filter { touches($0.display) }, displays: displays.filter(touches),
            style: style, action: action, appName: owner?.appName, bundleID: owner?.bundleID,
            apps: VisibleWindows.apps(in: [rect] + others, of: windows, overlays: overlays, first: owner), marks: drawn))
    }

    private func end(with selection: Selection?) {
        guard let finish else { return }
        self.finish = nil
        search?.cancel()
        settled.cancel()
        marks?.release()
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

    func movePointer(to target: CGPoint) { point = target }

    private func track() {
        let raw = environment.pointer()
        let inside = CGPoint(x: raw.x.clamped(model.bounds.minX, model.bounds.maxX), y: raw.y.clamped(model.bounds.minY, model.bounds.maxY))
        point = (displays.first { $0.frame.contains(inside) })?.snapped(inside) ?? inside
    }

    func modifiers(_ flags: NSEvent.ModifierFlags) -> AreaModel.Modifiers {
        var result = AreaModel.Modifiers()
        if flags.contains(.shift) { result.insert(.proportional) }
        if flags.contains(.option) { result.insert(.fromCenter) }
        if isRelocating { result.insert(.relocating) }
        return result
    }
}

/// The key hints disappear once the user has made a few captures.
enum HintCounter {
    private static let key = PreferenceKey("selection.hintsShown", 0)
    private static let limit = 3

    static func shouldShow(_ preferences: Preferences) -> Bool { preferences[key] < limit }
    static func count(_ preferences: Preferences) { if shouldShow(preferences) { preferences[key] += 1 } }
}
