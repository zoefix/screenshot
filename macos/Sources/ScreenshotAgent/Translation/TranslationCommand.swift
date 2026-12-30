import AppKit
import ScreenshotKit

/// What of a translation is shown. The numbers are the keys for it.
enum TranslationMode: Int, CaseIterable {
    case original = 1, translation, both

    var name: String {
        switch self {
        case .original: L("translate.original")
        case .translation: L("translate.translation")
        case .both: L("translate.both")
        }
    }
}

/// What can be done with a translation, by key, by button or from the menu.
enum TranslationCommand: Equatable {
    case show(TranslationMode)
    case copyPicture, copyText, save, pin, edit, languages
    /// Opens the block that Tab has reached, or copies the picture and closes everything.
    case confirm
    /// Closes whatever was opened last.
    case stepBack
    case close
    /// Forward or backward through the blocks.
    case walk(Int)
    case move(dx: CGFloat, dy: CGFloat)

    /// What a key means, or nil.
    init?(_ event: NSEvent) {
        let flags = event.modifierFlags, isShifted = flags.contains(.shift), step: CGFloat = isShifted ? 10 : 1
        let letter = event.charactersIgnoringModifiers?.lowercased() ?? ""
        if flags.contains(.command) {
            switch letter {
            case "c": self = isShifted ? .copyText : .copyPicture
            case "s": self = .save
            case "w": self = .close
            default: return nil
            }
            return
        }
        guard !flags.contains(.control) else { return nil }
        switch Int(event.keyCode) {
        case KeyCode.escape: self = .stepBack
        case KeyCode.returnKey, KeyCode.enter: self = .confirm
        case KeyCode.tab: self = .walk(isShifted ? -1 : 1)
        case KeyCode.left: self = .move(dx: -step, dy: 0)
        case KeyCode.right: self = .move(dx: step, dy: 0)
        case KeyCode.up: self = .move(dx: 0, dy: -step)
        case KeyCode.down: self = .move(dx: 0, dy: step)
        default:
            switch letter {
            case "s": self = .save
            case "p": self = .pin
            case "e": self = .edit
            case "l": self = .languages
            default:
                guard let number = Int(letter), let mode = TranslationMode(rawValue: number) else { return nil }
                self = .show(mode)
            }
        }
    }
}
