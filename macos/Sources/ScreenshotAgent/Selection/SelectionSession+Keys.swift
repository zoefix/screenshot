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
        if stage == .selected, let marks, let change = MarkController.Command(event, step: 1 / scale), marks.controller.perform(change) {
            return true
        }
        switch Int(event.keyCode) {
        case KeyCode.escape: escape()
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
            default: return false
            }
        case .drawing: return false
        case .selected:
            if letter == "c" { complete(.copy) } else if letter == "s" { complete(.save) } else if command {
                return false
            } else if letter == "f" { changeStyle() } else if let tool = MarkTool(digit: letter) { choose(tool) } else {
                guard let action = SelectionBar.Action(letter: letter) else { return false }
                perform(action)
            }
        }
        return true
    }

    private func confirm() {
        switch stage {
        case .selected: complete(purpose.decision ?? .copy)
        case .drawing: settle()
        case .proposing:
            guard let display = displays.first(where: { $0.frame.contains(point) }) else { return }
            model.select(display.frame)
            stage = .selected
            complete(purpose.decision ?? .copy)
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
        let step = (shift ? 10 : 1) / scale
        guard stage == .selected else { return movePointer(dx * step, dy * step) }
        leaveWindow()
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
        movePointer(to: target)
        if model.drag != nil { model.continueDrag(to: point) } else { propose() }
        refresh()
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

enum KeyCode {
    static let returnKey = 36, enter = 76, tab = 48, space = 49, escape = 53
    static let left = 123, right = 124, down = 125, up = 126
}
