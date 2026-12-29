import SwiftUI

/// A made-up page without words, as something to look at and to practise on. Scales to any size.
struct SampleDocument: View {
    nonisolated static let size = CGSize(width: 480, height: 270)

    var body: some View {
        Canvas { context, size in
            context.scaleBy(x: size.width / Self.size.width, y: size.height / Self.size.height)
            let pen = Pen(context: context)
            pen.article()
            pen.buttons()
            pen.chart()
        }
        .background(.white)
        .accessibilityHidden(true)
    }
}

/// Draws in the coordinates of `SampleDocument.size`.
private struct Pen {
    let context: GraphicsContext

    private let ink = Color(red: 0.11, green: 0.12, blue: 0.15)
    private let accent = Color.accentColor

    init(context: GraphicsContext) { self.context = context }

    func article() {
        bar(26, 28, 176, 15, ink)
        bar(26, 52, 226, 7, ink.opacity(0.28))
        let steps: [(title: CGFloat, lines: [CGFloat])] = [(104, [188]), (78, [206, 128]), (92, [164])]
        var y: CGFloat = 80
        for step in steps {
            bar(26, y, 17, 17, accent.opacity(0.16))
            bar(32, y + 6, 5, 5, accent)
            bar(54, y + 2, step.title, 8, ink.opacity(0.85))
            for (index, width) in step.lines.enumerated() {
                bar(54, y + 17 + CGFloat(index) * 11, width, 6, ink.opacity(0.2))
            }
            y += 33 + CGFloat(step.lines.count) * 11
        }
    }

    func buttons() {
        bar(26, 222, 80, 25, accent, radius: 7)
        bar(46, 231, 40, 7, .white)
        bar(114, 222, 72, 25, accent.opacity(0.13), radius: 7)
        bar(132, 231, 36, 7, accent)
    }

    func chart() {
        bar(300, 28, 154, 219, ink.opacity(0.035), radius: 12)
        bar(316, 45, 58, 8, ink.opacity(0.85))
        bar(316, 60, 40, 6, ink.opacity(0.2))
        let values: [CGFloat] = [0.92, 0.78, 0.84, 0.6, 0.52, 0.44, 0.36]
        for (index, value) in values.enumerated() {
            let height = 118 * value
            let color = index == values.count - 1 ? accent : accent.opacity(0.24)
            bar(316 + CGFloat(index) * 18.4, 206 - height, 12, height, color, radius: 3)
        }
        bar(316, 222, 62, 7, accent)
    }

    private func bar(
        _ x: CGFloat, _ y: CGFloat, _ width: CGFloat, _ height: CGFloat, _ color: Color, radius: CGFloat? = nil
    ) {
        let frame = CGRect(x: x, y: y, width: width, height: height)
        let path = Path(roundedRect: frame, cornerRadius: radius ?? height / 2, style: .continuous)
        context.fill(path, with: .color(color))
    }
}
