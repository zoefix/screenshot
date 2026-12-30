import Foundation
import ScreenshotKit

/// What can be done with the captures that are selected.
nonisolated enum HistoryAction: String, CaseIterable, Sendable {
    case preview, edit, copy, read, translate, save, reveal, stack, line, delete

    /// More at once would take long, open too many windows or fill the clipboard.
    static let mostTogether = 20

    var title: String {
        switch self {
        case .preview: L("history.preview")
        case .edit: L("studio.menu.edit")
        case .copy: L("action.copy")
        case .read: L("history.read")
        case .translate: L("selection.translate")
        case .save: L("action.save")
        case .reveal: L("thumbnail.reveal")
        case .stack: L("history.combine.down")
        case .line: L("history.combine.across")
        case .delete: L("history.delete")
        }
    }

    var symbol: String {
        switch self {
        case .preview: "eye"
        case .edit: "pencil.tip"
        case .copy: "doc.on.doc"
        case .read: "text.viewfinder"
        case .translate: "translate"
        case .save: "square.and.arrow.down"
        case .reveal: "folder"
        case .stack: "rectangle.split.1x2"
        case .line: "rectangle.split.2x1"
        case .delete: "trash"
        }
    }

    /// The one that does the same, if there is one.
    var key: String? {
        switch self {
        case .preview: "␣"
        case .edit: "↩"
        case .copy: "⌘C"
        case .read: "O"
        case .translate: "T"
        case .save: "⌘S"
        case .delete: "⌫"
        case .reveal, .stack, .line: nil
        }
    }

    /// How many captures it takes.
    var amounts: ClosedRange<Int> {
        switch self {
        case .preview, .save, .reveal, .delete: 1...Int.max
        case .edit, .copy, .read: 1...Self.mostTogether
        case .translate: 1...1
        case .stack, .line: 2...Self.mostTogether
        }
    }
}

/// Says that something worked, and goes away by itself.
struct HistoryNotice: Equatable {
    let id = UUID()
    let text: String
    let symbol: String
    /// What came of it, to be shown in the Finder.
    var files: [URL] = []
}

/// Something did not work, and the user has to know.
nonisolated enum HistoryFailure: Error, Equatable, Sendable {
    /// An image was not finished. It is still in the history.
    case image
    /// A file was not written into the folder with this name.
    case saving(String)
    /// Several images together have too many pixels.
    case tooLarge
    /// What was dropped is no image.
    case foreign
    case deleting

    var title: String {
        switch self {
        case .image, .saving: L("editor.save.failed")
        case .tooLarge: L("history.failed.large")
        case .foreign: L("history.failed.drop")
        case .deleting: L("history.failed.delete")
        }
    }

    var note: String {
        switch self {
        case .image: L("history.failed.image.note")
        case .saving(let folder): L("editor.save.failed.note", folder)
        case .tooLarge: L("history.failed.large.note")
        case .foreign: L("open.failed")
        case .deleting: L("history.failed.delete.note")
        }
    }
}
