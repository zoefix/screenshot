import AppKit
import Canvas
import ScreenshotCore
import ScreenshotKit

/// The keyboard: everything works without a mouse.
extension SelectionSession {
    /// Returns false when the key means nothing here.
    func keyPressed(_ event: NSEvent) -> Bool {
        let command = event.modifierFlags.contains(.command), shift = event.modifierFlags.contains(.shift)
        if event.charactersIgnoringModifiers == "?", purpose.decision == nil {
            helpKey = event.keyCode
            if let view = view(at: point) { chrome.showKeys(in: view) }
            return true
        }
        if stage == .selected {
            if Int(event.keyCode) == KeyCode.tab {
                walk(shift ? -1 : 1)
                return true
            }
            if chrome.hasKeyboard, pressedInBar(Int(event.keyCode)) { return true }
            // The arrows move the pointer while a color is picked.
            if !isPickingColor, let marks, let change = MarkController.Command(event, step: 1 / scale), marks.controller.perform(change) {
                return true
            }
        }
        switch Int(event.keyCode) {
        case KeyCode.escape: escape()
        case KeyCode.returnKey, KeyCode.enter: confirm()
        case KeyCode.tab:
            changeLevel(by: shift ? -1 : 1)
            if stage == .proposing, let candidate = currentCandidate { Announcement.say(text(of: candidate)) }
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
        if event.keyCode == helpKey {
            helpKey = nil
            chrome.hideKeys()
        }
    }

    func modifiersChanged(_ event: NSEvent) {
        guard model.drag != nil else { return }
        model.continueDrag(to: point, modifiers(event.modifierFlags))
        refresh()
    }

    private var scale: CGFloat { displays.first { $0.frame.contains(point) }?.scale ?? 2 }

    private func escape() {
        if isPickingColor || isMeasuring || (stage == .selected && marks?.controller.perform(.deselect) == true) {
            isPickingColor = false
            isMeasuring = false
            return refresh()
        }
        if mayLoseMarks() { cancel() }
    }

    private func letter(_ letter: String?, command: Bool) -> Bool {
        guard let letter else { return false }
        switch stage {
        case .proposing:
            guard !command else { return false }
            let purposes: [String: Purpose] = ["o": .text, "t": .translation, "r": .recording]
            if let wanted = purposes[letter] {
                changePurpose(to: wanted)
                return true
            }
            guard purpose.decision == nil else { return false }
            switch letter {
            case "c": copyReadout()
            case "m" where !frames.isEmpty:
                isMeasuring.toggle()
                refresh()
                if isMeasuring, let readout { Announcement.say(readout) }
            default: return false
            }
        case .drawing: return false
        case .selected:
            switch letter {
            case "c": complete(.copy)
            case "s": complete(.save)
            case _ where command: return false
            case "f": changeStyle()
            case "d": chrome.badge.type()
            default:
                if let tool = MarkTool(digit: letter) {
                    choose(tool)
                } else {
                    guard let action = SelectionBar.Action(letter: letter) else { return false }
                    perform(action)
                }
            }
        }
        return true
    }

    private func confirm() {
        switch stage {
        case .selected: if isPickingColor { pickColor() } else { complete(purpose.decision ?? .copy) }
        case .drawing: release()
        case .proposing:
            guard let display = displays.first(where: { $0.frame.contains(point) }) else { return }
            model.select(display.frame)
            stage = .selected
            complete(purpose.decision ?? .copy)
        }
    }

    /// Holding Space moves an area while it is drawn. Without a mouse it starts drawing at the pointer, and a second time at the same place it
    /// is a click.
    private func spacePressed(isRepeat: Bool) {
        guard !isRepeat else { return }
        switch stage {
        case .drawing: if isDrawnByKeys, model.isEmpty { release() } else { isRelocating = true }
        case .proposing:
            model.beginDrawing(at: point)
            stage = .drawing
            isDrawnByKeys = true
            refresh()
        case .selected: if isPickingColor { pickColor() }
        }
    }

    /// Where the mouse button would be let go. Without an area it has been a click on what is under the pointer.
    private func release() {
        let isClick = isDrawnByKeys && model.isEmpty
        settle()
        if isClick { takeCandidate() }
    }

    private func arrow(_ dx: CGFloat, _ dy: CGFloat, _ command: Bool, _ shift: Bool) {
        let step = (shift ? 10 : 1) / scale
        guard stage == .selected, !isPickingColor else { return movePointer(dx * step, dy * step) }
        leaveWindow()
        if command {
            model.grow(dx: dx * step, dy: dy * step, step: 1 / scale)
        } else {
            model.nudge(dx: dx * step, dy: dy * step)
        }
        refresh()
        settled.say { [weak self] in command ? self?.selectedText : self?.placeText }
    }

    private func movePointer(_ dx: CGFloat, _ dy: CGFloat) {
        let target = CGPoint(
            x: (point.x + dx).clamped(model.bounds.minX, model.bounds.maxX - 0.5),
            y: (point.y + dy).clamped(model.bounds.minY, model.bounds.maxY - 0.5))
        guard displays.contains(where: { $0.frame.contains(target) }) else { return }
        CGWarpMouseCursorPosition(target)
        // Otherwise the pointer sticks for a quarter of a second.
        CGAssociateMouseAndMouseCursorPosition(1)
        movePointer(to: target)
        if model.drag != nil { model.continueDrag(to: point, isRelocating ? .relocating : []) } else if stage == .proposing { propose() }
        refresh()
        settled.say { [weak self] in self?.pointerText }
    }

    private func copyReadout() {
        guard let readout else { return }
        let symbol = isMeasuring ? "ruler" : "eyedropper"
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(readout, forType: .string)
        cancel()
        Toast.show(L("color.copied", readout), symbol: symbol)
    }
}

// MARK: Without a mouse

extension SelectionSession {
    /// Tab goes from the area to the marks on it, then to their options and to the tools, and back to the area.
    private func walk(_ step: Int) {
        let controller = marks?.controller, hasMark = controller?.document.selection() != nil
        if chrome.hasKeyboard {
            guard !chrome.walk(step) else { return }
            leaveBars()
            // The mark whose options these were is still selected.
            if step < 0, hasMark || controller?.perform(.walk(step)) == true { return }
        } else if step > 0 || hasMark {
            if controller?.perform(.walk(step)) == true || step > 0 && chrome.walk(step) { return }
        } else if chrome.walk(step) {
            return
        }
        controller?.select(nil)
        if let words = selectedText { Announcement.say(words) }
    }

    /// The arrows go from button to button, and Escape goes back. Returns false when the key means the same as everywhere.
    private func pressedInBar(_ key: Int) -> Bool {
        switch key {
        case KeyCode.escape: leaveBars()
        case KeyCode.space: chrome.press()
        case KeyCode.left, KeyCode.up: chrome.move(-1)
        case KeyCode.right, KeyCode.down: chrome.move(1)
        default: return false
        }
        return true
    }

    private func leaveBars() {
        for view in views where view.window?.firstResponder !== view { view.window?.makeFirstResponder(view) }
    }

    // MARK: What VoiceOver says

    var selectedText: String? {
        guard stage == .selected, let size = outputPixels else { return nil }
        return L("selection.announce", Int(size.width), Int(size.height))
    }

    /// Where the area is on its display.
    private var placeText: String? {
        guard stage == .selected, let rect = model.rect, let display = displays.first(where: { $0.frame.intersects(rect) }) else { return nil }
        let place = display.pixels(of: rect).origin
        return L("access.area.place", Int(place.x), Int(place.y))
    }

    /// What is under the pointer, or how large the area has become by now.
    private var pointerText: String? {
        switch stage {
        case .proposing: isMeasuring ? readout : currentCandidate.map(text(of:))
        case .drawing: outputPixels?.spokenText
        case .selected: isPickingColor ? readout : nil
        }
    }

    private func text(of candidate: Candidate) -> String {
        let name = switch candidate.kind {
        case .element: L("access.element")
        case .window(let window): window.appName ?? L("history.kind.window")
        case .display: L("history.kind.display")
        }
        let scale = displays.first { $0.frame.intersects(candidate.rect) }?.scale ?? 2
        return name + ", " + CGSize(width: candidate.rect.width * scale, height: candidate.rect.height * scale).spokenText
    }
}

enum KeyCode {
    static let returnKey = 36, enter = 76, tab = 48, space = 49, escape = 53
    static let left = 123, right = 124, down = 125, up = 126
}
