import AppKit
import Canvas
import ScreenshotCore
import ScreenshotKit
import SwiftUI

/// The same tools as in the selection, floating below the image. While cropping, the proportions take their place.
struct EditorPalette: View {
    let model: EditorModel

    var body: some View {
        // The controller is no observable object. Everything it changes counts the revision up.
        let _ = model.revision
        GlassEffectContainer(spacing: 8) {
            VStack(spacing: 8) {
                if let crop = model.crop {
                    CropBar(crop: crop, scale: model.scale) { model.endCropping(applying: $0) }
                } else {
                    let options = model.controller.options
                    if !options.isEmpty { OptionsBar(options: options, model: model) }
                    ToolBar(model: model)
                }
            }
        }
        .glides(with: model.crop == nil)
        .glides(with: model.controller.styledTool)
    }
}

private struct ToolBar: View {
    let model: EditorModel

    var body: some View {
        // As above: without this it would not notice when another tool is chosen.
        let _ = model.revision
        let controller = model.controller
        HStack(spacing: 8) {
            PaletteGroup {
                ForEach(MarkTool.toolbar + MarkTool.extra, id: \.self) { tool in
                    PaletteButton(
                        name: tool.name, help: tool.digit.map { "\(tool.name) (\($0))" } ?? tool.name, isChosen: controller.tool == tool
                    ) { controller.choose(tool) } label: { Image(systemName: tool.symbol) }
                }
            }
            PaletteGroup {
                PaletteButton(name: L("action.undo"), help: L("action.undo") + " (⌘Z)") { _ = controller.perform(.undo) } label: {
                    Image(systemName: "arrow.uturn.backward")
                }
                .disabled(!controller.canUndo)
                PaletteButton(name: L("studio.menu.redo"), help: L("studio.menu.redo") + " (⇧⌘Z)") { _ = controller.perform(.redo) } label: {
                    Image(systemName: "arrow.uturn.forward")
                }
                .disabled(!controller.canRedo)
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(L("editor.tools"))
    }
}

private struct OptionsBar: View {
    let options: [MarkOption]
    let model: EditorModel

    var body: some View {
        let _ = model.revision
        let controller = model.controller
        PaletteGroup {
            ForEach(Array(options.enumerated()), id: \.element.id) { index, option in
                if index > 0 { Divider().frame(height: 16).padding(.horizontal, 4) }
                ForEach(option.choices) { choice in
                    let isChosen = controller.style.flatMap(option.chosen) == choice.id
                    PaletteButton(name: choice.name, help: choice.name, isChosen: isChosen, isSwatch: option.id == "color", side: 24) {
                        controller.apply(option, choice.id)
                    } label: { OptionPicture(picture: choice.picture) }
                }
            }
            if options.contains(where: { $0.id == "color" }) {
                PaletteButton(name: L("marks.pickColor"), help: L("marks.pickColor"), side: 24, action: pickColor) {
                    Image(systemName: "eyedropper").font(.system(size: 11.5, weight: .medium))
                }
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(L("marks.options"))
    }

    private func pickColor() {
        Task {
            guard let color = await NSColorSampler().sample().flatMap({ RGB($0.cgColor) }) else { return }
            model.controller.apply(color: color.value)
        }
    }
}

private struct OptionPicture: View {
    let picture: MarkOption.Picture

    var body: some View {
        switch picture {
        case .symbol(let name): Image(systemName: name).font(.system(size: 11.5, weight: .medium))
        case .dot(let diameter): Image(systemName: "circle.fill").font(.system(size: diameter * 0.82))
        case .text(let text): Text(verbatim: text).font(.system(size: 11.5, weight: .semibold))
        case .color(let hex):
            Circle()
                .fill(Color(RGB(hex: hex)))
                .strokeBorder(.white.opacity(0.85), lineWidth: 1.5)
                .frame(width: 14, height: 14)
                .shadow(color: .black.opacity(0.25), radius: 1)
        }
    }
}

struct PaletteGroup<Content: View>: View {
    @ViewBuilder var content: Content

    var body: some View {
        HStack(spacing: 2) { content }
            .padding(4)
            .glassEffect(.regular, in: .capsule)
    }
}

private struct PaletteButton<Picture: View>: View {
    let name: String
    let help: String
    var isChosen = false
    /// The color itself would hide that it is chosen.
    var isSwatch = false
    var side: CGFloat = 28
    let action: () -> Void
    @ViewBuilder var label: Picture
    @State private var isHovered = false
    @Environment(\.isEnabled) private var isEnabled
    @Environment(\.colorSchemeContrast) private var contrast
    @Environment(\.accessibilityDifferentiateWithoutColor) private var isColorless

    var body: some View {
        Button(action: action) {
            label
                .font(.system(size: 13.5, weight: .medium))
                .foregroundStyle(isChosen ? AnyShapeStyle(.white) : AnyShapeStyle(.primary))
                .opacity(isEnabled ? 1 : 0.35)
                .frame(width: side, height: side)
                .background { Circle().fill(isChosen ? AnyShapeStyle(.tint) : AnyShapeStyle(.primary.opacity(isHovered && isEnabled ? 0.1 : 0))) }
                .overlay {
                    if isChosen, isSwatch || isColorless || contrast == .increased { Circle().strokeBorder(.white, lineWidth: 1.5) }
                }
                .contentShape(.circle)
        }
        .buttonStyle(.plain)
        .onHover { isHovered = $0 }
        .help(help)
        .accessibilityLabel(name)
        .accessibilityAddTraits(isChosen ? .isSelected : [])
    }
}
