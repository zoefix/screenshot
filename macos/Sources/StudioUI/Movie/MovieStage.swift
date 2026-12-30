import AppKit
import ScreenshotKit
import SwiftUI

/// The movie the way it will be: only the part that is left, with everything the style puts around it. While somebody is
/// cropping, all of the picture is there.
struct MovieStage: View {
    let model: MovieModel

    var body: some View {
        let isCropping = model.crop != nil, look = isCropping ? nil : model.job.look
        let area = isCropping ? model.bounds : model.area, scale = CGFloat(model.job.scale)
        let picture = CGSize(width: area.width / scale, height: area.height / scale), padding = look?.padding ?? .init()
        let whole = CGSize(width: picture.width + padding.left + padding.right, height: picture.height + padding.top + padding.bottom)
        GeometryReader { space in
            let factor = min(space.size.width / whole.width, space.size.height / whole.height)
            let radius = look.map { CGFloat($0.cornerRadius(forContent: picture)) * factor } ?? 12
            let corners = RoundedRectangle(cornerRadius: isCropping ? 0 : radius, style: .continuous)
            ZStack(alignment: .topLeading) {
                if let look { surface(look, whole) }
                player(area)
                    .clipShape(corners)
                    .background { if let shadow = look?.shadow { corners.fill(.black).shadow(shadow, factor) } }
                    .frame(width: picture.width * factor, height: picture.height * factor)
                    .offset(x: padding.left * factor, y: padding.top * factor)
            }
            .frame(width: whole.width * factor, height: whole.height * factor, alignment: .topLeading)
            .clipShape(.rect(cornerRadius: look?.backdrop == nil ? 0 : 12, style: .continuous))
            .shadow(color: .black.opacity(isCropping || look != nil && look?.backdrop == nil ? 0 : 0.28), radius: 18, y: 8)
            // On top of everything that is cut off, because the handles reach beyond the picture.
            .overlay { if let crop = model.crop { MovieCropView(crop: crop) { model.endCropping(applying: $0) } } }
            .position(x: space.size.width / 2, y: space.size.height / 2)
        }
        .glides(with: model.job.look)
        .glides(with: model.job.crop)
    }

    private func player(_ area: CGRect) -> some View {
        let all = model.bounds
        let part = CGRect(x: area.minX / all.width, y: area.minY / all.height, width: area.width / all.width, height: area.height / all.height)
        return PlayerView(player: model.player, part: part)
            .onTapGesture { model.togglePlaying() }
            .accessibilityLabel(L("movie.preview"))
            .accessibilityAddTraits(.isButton)
    }

    @ViewBuilder private func surface(_ look: OutputLook, _ size: CGSize) -> some View {
        switch look.backdrop {
        case .gradient(let stops, let angle): LinearGradient(stops, angle: angle, on: size)
        case .wallpaper: DesktopPicture()
        case nil: Checkerboard().clipShape(.rect(cornerRadius: 12, style: .continuous))
        }
    }
}

private extension View {
    func shadow(_ shadow: OutputLook.Shadow, _ factor: CGFloat) -> some View {
        self.shadow(color: .black.opacity(shadow.opacity), radius: shadow.sigma * factor, y: shadow.offsetY * factor)
    }
}

/// The handles for the part of the picture to keep, on top of the whole picture.
private struct MovieCropView: NSViewRepresentable {
    let crop: CropModel
    let end: (Bool) -> Void

    func makeNSView(context: Context) -> CropView { CropView(crop, end) }

    func updateNSView(_ view: CropView, context: Context) {
        // Reading it is what makes the view follow it.
        _ = crop.area
        view.needsLayout = true
    }

    final class CropView: NSView {
        private let crop: CropModel
        private let end: (Bool) -> Void
        private let overlay = CropOverlay()

        init(_ crop: CropModel, _ end: @escaping (Bool) -> Void) {
            self.crop = crop
            self.end = end
            super.init(frame: .zero)
            wantsLayer = true
            layer?.addSublayer(overlay)
            setAccessibilityLabel(L("editor.crop"))
        }

        @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

        override var isFlipped: Bool { true }
        override var acceptsFirstResponder: Bool { true }
        override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            window?.makeFirstResponder(self)
        }

        /// Points of this view for each pixel of the movie.
        private var factor: CGFloat { bounds.width / max(crop.model.bounds.width, 1) }
        private var reach: CGFloat { 14 / max(factor, 0.001) }

        override func layout() {
            super.layout()
            overlay.frame = bounds
            overlay.show(crop.area.applying(CGAffineTransform(scaleX: factor, y: factor)), in: bounds)
        }

        override func updateTrackingAreas() {
            super.updateTrackingAreas()
            trackingAreas.forEach(removeTrackingArea)
            addTrackingArea(NSTrackingArea(rect: .zero, options: [.mouseMoved, .cursorUpdate, .activeInKeyWindow, .inVisibleRect], owner: self))
        }

        private func point(_ event: NSEvent) -> CGPoint {
            let place = convert(event.locationInWindow, from: nil)
            return CGPoint(x: place.x / max(factor, 0.001), y: place.y / max(factor, 0.001))
        }

        override func mouseDown(with event: NSEvent) {
            window?.makeFirstResponder(self)
            if event.clickCount == 2 { return end(true) }
            crop.pointerDown(at: point(event), reach: reach)
            updateCursor(event)
        }

        override func mouseDragged(with event: NSEvent) {
            crop.pointerDragged(to: point(event), proportional: event.modifierFlags.contains(.shift), fromCenter: event.modifierFlags.contains(.option))
            needsLayout = true
        }

        override func mouseUp(with event: NSEvent) {
            crop.pointerUp()
            updateCursor(event)
        }

        override func mouseMoved(with event: NSEvent) { updateCursor(event) }
        override func cursorUpdate(with event: NSEvent) { updateCursor(event) }
        private func updateCursor(_ event: NSEvent) { crop.cursor(at: point(event), reach: reach).set() }

        override func keyDown(with event: NSEvent) {
            let step: CGFloat = event.modifierFlags.contains(.shift) ? 10 : 1
            switch event.keyCode {
            case 36, 76: end(true)
            case 53: end(false)
            case 123: crop.nudge(dx: -step, dy: 0)
            case 124: crop.nudge(dx: step, dy: 0)
            case 125: crop.nudge(dx: 0, dy: step)
            case 126: crop.nudge(dx: 0, dy: -step)
            default: super.keyDown(with: event)
            }
            needsLayout = true
        }
    }
}
