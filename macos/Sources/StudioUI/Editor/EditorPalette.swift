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
                    CropBar(crop: crop, model: model)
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
                    PaletteButton(name: choice.name, help: choice.name, isChosen: isChosen, side: 24) {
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

private struct CropBar: View {
    let crop: CropModel
    let model: EditorModel

    var body: some View {
        HStack(spacing: 10) {
            PaletteGroup {
                ForEach(CropModel.Ratio.allCases) { ratio in
                    let isChosen = crop.ratio == ratio
                    Button { crop.choose(ratio) } label: {
                        Text(name(of: ratio))
                            .font(.system(size: 12.5, weight: .medium))
                            .foregroundStyle(isChosen ? AnyShapeStyle(.white) : AnyShapeStyle(.primary))
                            .padding(.horizontal, 10)
                            .frame(height: 28)
                            .background { if isChosen { Capsule().fill(.tint) } }
                            .contentShape(.capsule)
                    }
                    .buttonStyle(.plain)
                    .accessibilityAddTraits(isChosen ? .isSelected : [])
                }
            }
            Text(verbatim: "\(Int((crop.area.width * model.scale).rounded())) × \(Int((crop.area.height * model.scale).rounded()))")
                .font(.system(size: 12.5, weight: .semibold))
                .monospacedDigit()
                .padding(.horizontal, 14)
                .frame(height: 38)
                .glassEffect(.regular, in: .capsule)
            Button(L("editor.crop.reset")) { crop.reset() }.buttonStyle(.glass).disabled(crop.area == crop.model.bounds)
            Button(L("action.cancel")) { model.endCropping(applying: false) }.buttonStyle(.glass)
            Button(L("editor.crop.apply")) { model.endCropping(applying: true) }.buttonStyle(.glassProminent)
        }
        .controlSize(.large)
    }

    private func name(of ratio: CropModel.Ratio) -> String {
        switch ratio {
        case .free: L("editor.crop.free")
        case .original: L("editor.crop.original")
        case .square: "1:1"
        case .fourThree: "4:3"
        case .threeTwo: "3:2"
        case .wide: "16:9"
        case .tall: "9:16"
        }
    }
}

private struct PaletteGroup<Content: View>: View {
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
    var side: CGFloat = 28
    let action: () -> Void
    @ViewBuilder var label: Picture
    @State private var isHovered = false
    @Environment(\.isEnabled) private var isEnabled

    var body: some View {
        Button(action: action) {
            label
                .font(.system(size: 13.5, weight: .medium))
                .foregroundStyle(isChosen ? AnyShapeStyle(.white) : AnyShapeStyle(.primary))
                .opacity(isEnabled ? 1 : 0.35)
                .frame(width: side, height: side)
                .background { Circle().fill(isChosen ? AnyShapeStyle(.tint) : AnyShapeStyle(.primary.opacity(isHovered && isEnabled ? 0.1 : 0))) }
                .contentShape(.circle)
        }
        .buttonStyle(.plain)
        .onHover { isHovered = $0 }
        .help(help)
        .accessibilityLabel(name)
        .accessibilityAddTraits(isChosen ? .isSelected : [])
    }
}
