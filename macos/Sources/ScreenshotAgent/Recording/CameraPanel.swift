import AppKit
import IOSurface
import ScreenshotKit

/// The picture of the camera in a recording: a window of its own, so the system puts it into the movie for nothing. Drag to
/// move it, scroll or pinch to resize it, double-click for the other shape. It never leaves the area and never takes the keyboard.
final class CameraPanel: NSPanel {
    /// Everything there is to choose, for the other mouse button.
    var menuToShow: (() -> NSMenu)?

    private let preferences: Preferences
    private let content = CameraView()
    private var place: CameraPlace
    /// As the user wants it. There may be less room for it, and small steps need more than whole points.
    private var size: CGFloat
    /// The corner of the preferences that has been followed.
    private var corner: CameraCorner
    private var motion: SpringMotion?
    /// Where the pointer has taken hold of it, and where it has been since then.
    private var grip: CGVector?
    private var trail: [(time: TimeInterval, point: CGPoint)] = []
    private var saving: Task<Void, Never>?

    /// `area` is in desktop points.
    init(in area: CGRect, preferences: Preferences) {
        self.preferences = preferences
        size = CGFloat(preferences[Key.cameraSize])
        corner = preferences[Key.cameraCorner]
        place = CameraPlace(in: area, size: size, corner: corner)
        super.init(contentRect: Desktop.flipped(place.frame), styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        level = RecordLevel.companions
        collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle]
        isOpaque = false
        backgroundColor = .clear
        hasShadow = true
        hidesOnDeactivate = false
        isReleasedWhenClosed = false
        isMovable = false
        animationBehavior = .none
        contentView = content
        content.show(preferences[Key.cameraShape], isMirrored: preferences[Key.cameraMirrored], isAnimated: false)
        content.setAccessibilityCustomActions([
            action(L("record.camera.larger")) { $0.resize(to: $0.size * 1.25) }, action(L("record.camera.smaller")) { $0.resize(to: $0.size / 1.25) },
            action(L("record.camera.nextShape")) { $0.changeShape() }, action(L("record.options")) { $0.openMenu() },
        ])
        setAccessibilityLabel(L("record.camera"))
    }

    override var canBecomeKey: Bool { false }
    override func constrainFrameRect(_ frameRect: NSRect, to screen: NSScreen?) -> NSRect { frameRect }

    private var isCalm: Bool { AccessOptions.current.isCalm }

    func appear() {
        alphaValue = 0
        orderFrontRegardless()
        NSAnimationContext.runAnimationGroup { $0.duration = 0.18; animator().alphaValue = 1 }
    }

    func disappear() {
        guard contentView != nil else { return }
        motion?.stop()
        save()
        orderOut(nil)
        content.show(nil)
        contentView = nil
        close()
    }

    /// Nil when the camera has nothing to show any more.
    func show(_ picture: IOSurface?) { content.show(picture) }

    /// The preferences have changed, here or in the settings.
    func follow() {
        content.show(preferences[Key.cameraShape], isMirrored: preferences[Key.cameraMirrored], isAnimated: !isCalm)
        let wanted = CGFloat(preferences[Key.cameraSize])
        if saving == nil, wanted != size {
            size = wanted
            place.resize(to: size)
            glide()
        }
        if preferences[Key.cameraCorner] != corner { rest(in: preferences[Key.cameraCorner]) }
    }

    func rest(in corner: CameraCorner) {
        self.corner = corner
        place.rest(in: corner)
        spring()
    }

    // MARK: Place

    private func glide() {
        guard !isCalm else { return setFrame(Desktop.flipped(place.frame), display: true) }
        NSAnimationContext.runAnimationGroup { context in
            context.duration = 0.2
            context.timingFunction = CAMediaTimingFunction(controlPoints: 0.2, 0.9, 0.25, 1)
            animator().setFrame(Desktop.flipped(place.frame), display: true)
        } completionHandler: { [weak self] in
            MainActor.assumeIsolated { self?.invalidateShadow() }
        }
    }

    private func spring(_ velocity: CGVector = .zero) {
        motion?.stop()
        motion = nil
        let start = Desktop.flipped(frame).origin, size = place.frame.size
        guard !isCalm, start != place.origin else { return setFrame(Desktop.flipped(place.frame), display: true) }
        motion = SpringMotion(SpringCurve(start: start, end: place.origin, velocity: velocity), on: self) { [weak self] point in
            self?.setFrame(Desktop.flipped(CGRect(origin: point, size: size)), display: false)
        }
    }

    private func resize(to wanted: CGFloat) {
        motion?.stop()
        motion = nil
        size = wanted.clamped(to: CameraPlace.sizes)
        place.resize(to: size)
        // There is no more room than this.
        if place.size < size - 1 { size = place.size }
        setFrame(Desktop.flipped(place.frame), display: true)
        invalidateShadow()
        // Once the hand has come to rest, not with every step on the way.
        saving?.cancel()
        saving = Task {
            try? await Task.sleep(for: .milliseconds(400))
            if !Task.isCancelled { save() }
        }
    }

    private func save() {
        guard let saving else { return }
        saving.cancel()
        self.saving = nil
        preferences[Key.cameraSize] = Double(size)
    }

    private func changeShape() {
        preferences[Key.cameraShape] = preferences[Key.cameraShape] == .circle ? .square : .circle
        follow()
    }

    // MARK: Input

    override func mouseDown(with event: NSEvent) {
        if event.modifierFlags.contains(.control) { return showMenu(for: event) }
        motion?.stop()
        motion = nil
        let pointer = Desktop.pointer
        place.move(to: Desktop.flipped(frame).origin)
        grip = CGVector(dx: pointer.x - place.origin.x, dy: pointer.y - place.origin.y)
        trail = [(event.timestamp, pointer)]
    }

    override func mouseDragged(with event: NSEvent) {
        guard let grip else { return }
        let pointer = Desktop.pointer
        if trail.count > 5 { trail.removeFirst() }
        trail.append((event.timestamp, pointer))
        place.move(to: CGPoint(x: pointer.x - grip.dx, y: pointer.y - grip.dy))
        setFrameOrigin(Desktop.flipped(place.frame).origin)
    }

    override func mouseUp(with event: NSEvent) {
        guard grip != nil else { return }
        grip = nil
        if event.clickCount == 2 { changeShape() }
        // It goes on for a moment in the direction in which it was thrown.
        let speed = velocity(at: event.timestamp)
        place.move(to: CGPoint(x: place.origin.x + speed.dx * 0.12, y: place.origin.y + speed.dy * 0.12))
        place = place.settled
        corner = place.corner
        preferences[Key.cameraCorner] = corner
        spring(speed)
    }

    override func rightMouseDown(with event: NSEvent) { showMenu(for: event) }

    override func scrollWheel(with event: NSEvent) {
        let amount = event.hasPreciseScrollingDeltas ? event.scrollingDeltaY / 300 : event.scrollingDeltaY / 20
        if amount != 0 { resize(to: size * (1 + amount)) }
    }

    override func magnify(with event: NSEvent) { resize(to: size * (1 + event.magnification)) }

    /// In points per second, and nothing when the hand has stopped before letting go.
    private func velocity(at time: TimeInterval) -> CGVector {
        let recent = trail.filter { time - $0.time < 0.09 }
        guard let first = recent.first, let last = recent.last, last.time - first.time > 0.01 else { return .zero }
        let seconds = last.time - first.time
        return CGVector(
            dx: ((last.point.x - first.point.x) / seconds).clamped(-3000, 3000), dy: ((last.point.y - first.point.y) / seconds).clamped(-3000, 3000))
    }

    private func showMenu(for event: NSEvent) {
        if let menu = menuToShow?() { NSMenu.popUpContextMenu(menu, with: event, for: content) }
    }

    private func openMenu() { menuToShow?().popUp(positioning: nil, at: CGPoint(x: 0, y: content.bounds.maxY + 6), in: content) }

    private func action(_ name: String, _ perform: @escaping (CameraPanel) -> Void) -> NSAccessibilityCustomAction {
        NSAccessibilityCustomAction(name: name) { [weak self] in
            if let self { perform(self) }
            return true
        }
    }
}
