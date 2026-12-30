import AppKit
import ScreenshotKit

/// What the overlay shows for the state of the session.
extension SelectionSession {
    func refresh() {
        guard !isOver else { return }
        let isCandidate = stage == .proposing
        let rect = isCandidate ? currentCandidate?.rect : model.rect
        var appearance = SelectionView.Appearance(rect: rect, hasHandles: stage == .selected, isCandidate: isCandidate, others: others)
        if isMeasuring {
            // Nothing is dimmed or framed: what is on screen is what is measured.
            appearance = SelectionView.Appearance(rect: model.bounds, isOutlined: false)
            for view in views { view.update(appearance) }
            chrome.hideLoupe()
            guard let view = view(at: point), let frame = frames.first(where: { $0.display.id == view.display.id }),
                  let size = chrome.showRuler(frame, at: point, in: view) else { return chrome.hideRuler() }
            readout = "\(Int(size.width)) × \(Int(size.height))"
            return
        }
        chrome.hideRuler()
        if stage == .selected, let rect {
            appearance.cornerRadius = cornerRadius(for: rect)
        } else if case .window = currentCandidate?.kind, isCandidate {
            // Nobody tells how round a window is. This is right for most of them.
            appearance.cornerRadius = OutputLook.systemCornerRadius
        }
        for view in views { view.update(appearance) }
        if let marks, let rect, !isCandidate { marks.show(rect, cornerRadius: appearance.cornerRadius) }

        if purpose.decision == nil {
            showLoupe()
        } else {
            chrome.hideLoupe()
            showNote()
        }
        guard !isCandidate, purpose.decision == nil, let rect, let view = mainView(for: rect), let pixels = outputPixels else {
            chrome.hideSize()
            return chrome.hideBar()
        }
        let area = view.local(rect).intersection(view.bounds), isSettled = stage == .selected && model.drag == nil
        chrome.showSize(pixels, style: isSettled ? style.name : nil, around: area, in: view)
        if isSettled {
            chrome.showBar(around: area, in: view, marks: marks?.controller, isPickingColor: isPickingColor)
        } else {
            chrome.hideBar()
        }
    }

    func updateCursor() {
        let cursor: NSCursor = switch stage {
        case .proposing, .drawing: .crosshair
        case .selected: selectedCursor
        }
        cursor.set()
    }

    private var selectedCursor: NSCursor {
        if isPickingColor { return .crosshair }
        if let view = view(at: point), chrome.contains(CGPoint(x: point.x - view.display.frame.minX, y: point.y - view.display.frame.minY), in: view) {
            return .arrow
        }
        if case .moving = model.drag { return .closedHand }
        let isInside = model.rect?.contains(point) == true
        if let handle = model.handle(at: point, reach: 12, onlyDots: marks?.isInUse == true) {
            return handle.cursor
        }
        if isInside, let cursor = marks?.controller.cursor(at: point) { return cursor }
        return isInside ? .openHand : marks?.isInUse == true ? .arrow : .crosshair
    }

    private func showNote() {
        guard let view = view(at: point) else { return chrome.hideNote() }
        switch purpose {
        case .text: chrome.showNote("text.viewfinder", purpose.hint, at: point, in: view)
        case .translation: chrome.showNote("translate", purpose.hint, at: point, in: view)
        case .recording: chrome.showNote("record.circle", purpose.hint, at: point, in: view)
        case .image, .window: chrome.hideNote()
        }
    }

    private func showLoupe() {
        let isUseful = stage != .selected || isPickingColor || { if case .resizing = model.drag { true } else { false } }()
        guard isUseful, let view = view(at: point), let frame = frames.first(where: { $0.display.id == view.display.id }) else {
            return chrome.hideLoupe()
        }
        readout = chrome.showLoupe(frame, at: point, in: view, notation: preferences[Key.colorFormat])
    }

    /// 0xRRGGBB
    func pixelColor(at point: CGPoint) -> UInt32? {
        guard let frame = frames.first(where: { $0.display.frame.contains(point) }) else { return nil }
        let pixel = frame.display.pixel(at: point)
        return frame.picture.color(x: pixel.x, y: pixel.y).map { RGB(red: $0.red, green: $0.green, blue: $0.blue).value }
    }

    /// The selection shows the corners the finished image will have.
    private func cornerRadius(for rect: CGRect) -> CGFloat {
        guard style != .plain else { return 0 }
        let radius = preferences[Key.followSystemCorners] ? OutputLook.systemCornerRadius : preferences[Key.cornerRadius]
        return OutputLook(cornerRadius: radius).cornerRadius(forContent: rect.size)
    }

    var outputPixels: CGSize? {
        guard let rect = model.rect else { return nil }
        let scale = displays.filter { $0.frame.intersects(rect) }.map(\.scale).max() ?? 2
        return CGSize(width: (rect.width * scale).rounded(), height: (rect.height * scale).rounded())
    }

    func view(at point: CGPoint) -> SelectionView? { views.first { $0.display.frame.contains(point) } }

    private func mainView(for rect: CGRect) -> SelectionView? {
        views.max { area($0.display.frame.intersection(rect)) < area($1.display.frame.intersection(rect)) }
    }

    private func area(_ rect: CGRect) -> CGFloat { rect.isNull ? 0 : rect.width * rect.height }
}

extension SelectionSession.Purpose {
    /// What to do now.
    var hint: String {
        switch self {
        case .text: L("read.hint")
        case .translation: L("translate.hint")
        case .recording: L("record.hint")
        case .image, .window: L("selection.window")
        }
    }
}

extension OutputStyle {
    var name: String { L("style.\(rawValue)") }

    var next: OutputStyle {
        let all = OutputStyle.allCases
        return all[(all.firstIndex(of: self)! + 1) % all.count]
    }
}
