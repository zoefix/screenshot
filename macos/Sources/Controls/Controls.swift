import AppIntents
import SwiftUI
import WidgetKit

/// The buttons for Control Center and the menu bar.
@main struct Controls: WidgetBundle {
    var body: some Widget {
        CaptureControl()
        RecordingControl()
        TextControl()
        TranslationControl()
    }
}

struct CaptureControl: ControlWidget {
    var body: some ControlWidgetConfiguration {
        StaticControlConfiguration(kind: "io.github.zoefix.screenshot.controls.capture") {
            ControlWidgetButton(action: CaptureAction(.area)) { Label("Take Screenshot", systemImage: "viewfinder") }
        }
        .displayName("Take Screenshot")
        .description("Captures an area, a window or the whole screen, and copies the image.")
    }
}

struct RecordingControl: ControlWidget {
    var body: some ControlWidgetConfiguration {
        StaticControlConfiguration(kind: "io.github.zoefix.screenshot.controls.recording") {
            ControlWidgetButton(action: RecordingAction()) { Label("Record Screen", systemImage: "record.circle") }
        }
        .displayName("Record Screen")
        .description("Select what to record. The recording begins when you press the red button.")
    }
}

struct TextControl: ControlWidget {
    var body: some ControlWidgetConfiguration {
        StaticControlConfiguration(kind: "io.github.zoefix.screenshot.controls.text") {
            ControlWidgetButton(action: TextAction()) { Label("Copy Text from Screen", systemImage: "text.viewfinder") }
        }
        .displayName("Copy Text from Screen")
        .description("Select an area, and the text in it is copied.")
    }
}

struct TranslationControl: ControlWidget {
    var body: some ControlWidgetConfiguration {
        StaticControlConfiguration(kind: "io.github.zoefix.screenshot.controls.translation") {
            ControlWidgetButton(action: TranslationAction()) { Label("Translate Screen", systemImage: "translate") }
        }
        .displayName("Translate Screen")
        .description("Select an area, and the words in it change into your language.")
    }
}
