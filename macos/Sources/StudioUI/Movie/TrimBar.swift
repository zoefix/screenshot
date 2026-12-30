import ScreenshotKit
import SwiftUI

/// The whole movie at a glance, with two handles for the part to keep and the playhead in between.
struct TrimBar: View {
    static let height: CGFloat = 52
    private static let handle: CGFloat = 13

    let model: MovieModel
    @State private var isHovered = false

    var body: some View {
        GeometryReader { space in
            let width = space.size.width - 2 * Self.handle
            ZStack(alignment: .leading) {
                strip.frame(width: width).offset(x: Self.handle)
                shade(from: 0, to: model.start, width)
                shade(from: model.end, to: model.seconds, width)
                frame(width)
                playhead(width)
                edge(model.start, width, isStart: true)
                edge(model.end, width, isStart: false)
            }
            .contentShape(.rect)
            .gesture(DragGesture(minimumDistance: 0, coordinateSpace: .local).onChanged { value in
                model.pause()
                model.seek(to: second(at: value.location.x, width).clamped(to: model.start...model.end))
            })
        }
        .frame(height: Self.height)
        .coordinateSpace(.named("trim"))
    }

    private var strip: some View {
        HStack(spacing: 0) {
            ForEach(0..<MovieModel.pictures, id: \.self) { index in
                Color.primary.opacity(0.06)
                    .overlay {
                        if index < model.strip.count { Image(decorative: model.strip[index], scale: 2).resizable().aspectRatio(contentMode: .fill) }
                    }
                    .clipped()
            }
        }
        .clipShape(.rect(cornerRadius: 6, style: .continuous))
        .accessibilityHidden(true)
    }

    private func x(_ second: Double, _ width: CGFloat) -> CGFloat { model.seconds > 0 ? width * second / model.seconds : 0 }
    private func second(at x: CGFloat, _ width: CGFloat) -> Double { Double((x - Self.handle) / max(width, 1)) * model.seconds }

    private func shade(from first: Double, to second: Double, _ width: CGFloat) -> some View {
        Rectangle()
            .fill(.background.opacity(0.72))
            .frame(width: max(x(second, width) - x(first, width), 0))
            .offset(x: Self.handle + x(first, width))
            .allowsHitTesting(false)
    }

    private func frame(_ width: CGFloat) -> some View {
        RoundedRectangle(cornerRadius: 8, style: .continuous)
            .strokeBorder(model.isWhole ? AnyShapeStyle(.secondary.opacity(0.5)) : AnyShapeStyle(.yellow), lineWidth: 2.5)
            .frame(width: max(x(model.end, width) - x(model.start, width) + 2 * Self.handle, 0))
            .offset(x: x(model.start, width))
            .allowsHitTesting(false)
    }

    private func playhead(_ width: CGFloat) -> some View {
        Capsule()
            .fill(.white)
            .frame(width: 3)
            .padding(.vertical, -4)
            .shadow(color: .black.opacity(0.45), radius: 1.5)
            .offset(x: Self.handle + x(model.time, width) - 1.5)
            .allowsHitTesting(false)
            .accessibilityElement()
            .accessibilityLabel(L("access.movie.position"))
            .accessibilityValue(MovieTime.text(model.time))
            .accessibilityAdjustableAction { direction in
                model.pause()
                model.seek(to: (model.time + (direction == .increment ? 1 : -1)).clamped(to: model.start...model.end))
            }
    }

    private func edge(_ second: Double, _ width: CGFloat, isStart: Bool) -> some View {
        UnevenRoundedRectangle(
            topLeadingRadius: isStart ? 8 : 0, bottomLeadingRadius: isStart ? 8 : 0, bottomTrailingRadius: isStart ? 0 : 8, topTrailingRadius: isStart ? 0 : 8,
            style: .continuous)
            .fill(model.isWhole ? AnyShapeStyle(.secondary.opacity(0.7)) : AnyShapeStyle(.yellow))
            .overlay { Capsule().fill(model.isWhole ? .white : .black.opacity(0.6)).frame(width: 2.5, height: 18) }
            .frame(width: Self.handle)
            // Easier to get hold of than it looks.
            .contentShape(.rect.inset(by: -6))
            .offset(x: isStart ? x(second, width) : Self.handle + x(second, width))
            .pointerStyle(.frameResize(position: isStart ? .leading : .trailing))
            .gesture(DragGesture(minimumDistance: 1, coordinateSpace: .named("trim")).onChanged { value in
                let target = self.second(at: value.location.x + (isStart ? Self.handle / 2 : -Self.handle / 2), width)
                if isStart { model.setStart(target) } else { model.setEnd(target) }
            })
            .help(L(isStart ? "movie.start" : "movie.end") + (isStart ? " (I)" : " (O)"))
            .accessibilityElement()
            .accessibilityLabel(L(isStart ? "movie.start" : "movie.end"))
            .accessibilityValue(MovieTime.text(second))
            .accessibilityAdjustableAction { direction in
                let step = direction == .increment ? 0.1 : -0.1
                if isStart { model.setStart(model.start + step) } else { model.setEnd(model.end + step) }
            }
    }
}

enum MovieTime {
    /// `1:02.4`: minutes, seconds and tenths.
    static func text(_ seconds: Double) -> String {
        let tenths = Int((max(seconds, 0) * 10).rounded(.down))
        return String(format: "%d:%02d.%d", tenths / 600, tenths / 10 % 60, tenths % 10)
    }
}
