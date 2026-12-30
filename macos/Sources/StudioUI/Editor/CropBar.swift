import ScreenshotKit
import SwiftUI

/// The proportions to choose from, the size of what is left, and the ways out.
struct CropBar: View {
    let crop: CropModel
    /// Pixels for each unit of the area.
    let scale: CGFloat
    /// Told whether the area is to be kept.
    let end: (Bool) -> Void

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
            Text(verbatim: "\(Int((crop.area.width * scale).rounded())) × \(Int((crop.area.height * scale).rounded()))")
                .font(.system(size: 12.5, weight: .semibold))
                .monospacedDigit()
                .padding(.horizontal, 14)
                .frame(height: 38)
                .glassEffect(.regular, in: .capsule)
            Button(L("editor.crop.reset")) { crop.reset() }.buttonStyle(.glass).disabled(crop.area == crop.model.bounds)
            Button(L("action.cancel")) { end(false) }.buttonStyle(.glass)
            Button(L("editor.crop.apply")) { end(true) }.buttonStyle(.glassProminent)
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
