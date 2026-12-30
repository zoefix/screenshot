import AppKit
import ScreenshotKit
import SwiftUI
import UniformTypeIdentifiers

/// The backdrops as small swatches, a color well for the one that is a single color, and a button for the one that is a picture.
struct BackdropRow: View {
    @Environment(Studio.self) private var studio
    @Environment(\.isNarrow) private var isNarrow
    @State private var intake = PictureImport()

    var body: some View {
        let chosen = studio.preferences[Key.backdrop]
        Group {
            if isNarrow {
                VStack(alignment: .leading, spacing: 8) {
                    LabeledContent(L("studio.style.background"), value: name(of: chosen))
                    LazyVGrid(columns: [GridItem(.adaptive(minimum: 36), spacing: 6, alignment: .leading)], alignment: .leading, spacing: 6) {
                        swatches(chosen)
                    }
                }
            } else {
                LabeledContent {
                    HStack(spacing: 4) { swatches(chosen) }
                } label: {
                    Text(L("studio.style.background"))
                    Text(name(of: chosen))
                }
            }
        }
        .glides(with: chosen)
        .alert(L("history.failed.drop"), isPresented: $intake.hasFailed) {
            Button(L("action.close")) {}
        } message: {
            Text(L("open.failed"))
        }
    }

    @ViewBuilder private func swatches(_ chosen: BackdropChoice) -> some View {
        let solid = studio.preferences[Key.backdropColor]
        ForEach(BackdropChoice.allCases, id: \.self) { choice in
            if choice == .picture {
                PictureSwatch(isChosen: choice == chosen, intake: intake, browse: browse)
            } else {
                Swatch(name: name(of: choice), isChosen: choice == chosen) {
                    studio.preferences[Key.backdrop] = choice
                } sample: {
                    sample(of: Backdrop(choice, solid: solid))
                }
            }
        }
        if chosen == .solid {
            ColorPicker(L("studio.backdrop.solid"), selection: color, supportsOpacity: false)
                .labelsHidden()
                .padding(.leading, 4)
        }
        if chosen == .picture {
            Button(action: browse) { Image(systemName: "photo.badge.plus") }
                .controlSize(.small)
                .help(L("studio.picture.change"))
                .accessibilityLabel(L("studio.picture.change"))
                .padding(.leading, 4)
        }
    }

    @ViewBuilder private func sample(of backdrop: Backdrop) -> some View {
        if case .gradient(let stops, let angle) = backdrop {
            LinearGradient(stops, angle: angle, on: SwatchLayout.size)
        } else {
            Rectangle().fill(.quaternary).overlay { Image(systemName: "photo").font(.system(size: 11)) }
        }
    }

    private func name(of choice: BackdropChoice) -> String { L("studio.backdrop.\(choice.rawValue)") }

    private var color: Binding<CGColor> {
        Binding {
            (RGB(hex: studio.preferences[Key.backdropColor]) ?? RGB(hex: 0xE8ECF4)).cgColor
        } set: {
            if let color = RGB($0) { studio.preferences[Key.backdropColor] = color.hex }
        }
    }

    private func browse() {
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [.image]
        panel.message = L("studio.picture.message")
        panel.prompt = L("studio.picture.use")
        let answered = { (answer: NSApplication.ModalResponse) -> Void in
            if answer == .OK, let file = panel.url { intake.take(file, for: studio) }
        }
        if let window = NSApp.keyWindow {
            panel.beginSheetModal(for: window, completionHandler: answered)
        } else {
            panel.begin(completionHandler: answered)
        }
    }
}
