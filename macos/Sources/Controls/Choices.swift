import AppIntents

/// What a capture begins with. The names are parts of addresses.
enum CaptureKind: String, AppEnum {
    case area, window, screen, last

    static let typeDisplayRepresentation = TypeDisplayRepresentation(name: "Kind of Capture")
    static let caseDisplayRepresentations: [CaptureKind: DisplayRepresentation] = [
        .area: DisplayRepresentation(title: "Selected Area", image: .init(systemName: "viewfinder")),
        .window: DisplayRepresentation(title: "Window", image: .init(systemName: "macwindow")),
        .screen: DisplayRepresentation(title: "Whole Screen", image: .init(systemName: "display")),
        .last: DisplayRepresentation(title: "Last Area", image: .init(systemName: "arrow.counterclockwise")),
    ]
}

/// What to do with the image on the clipboard.
enum ClipboardUse: String, AppEnum {
    case edit, pin, text, translation

    static let typeDisplayRepresentation = TypeDisplayRepresentation(name: "Use of the Image")
    static let caseDisplayRepresentations: [ClipboardUse: DisplayRepresentation] = [
        .edit: DisplayRepresentation(title: "Edit", image: .init(systemName: "pencil.tip.crop.circle")),
        .pin: DisplayRepresentation(title: "Pin to Screen", image: .init(systemName: "pin")),
        .text: DisplayRepresentation(title: "Copy Text", image: .init(systemName: "text.viewfinder")),
        .translation: DisplayRepresentation(title: "Translate", image: .init(systemName: "translate")),
    ]
}
