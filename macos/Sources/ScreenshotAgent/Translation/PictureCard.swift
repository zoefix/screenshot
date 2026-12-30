import AppKit
import Canvas
import QuartzCore
import ScreenshotKit

/// A picture with round corners, and over it the words in another language. Inside of it everything is measured in pixels of
/// the picture. The zoom happens once, at the top.
final class PictureCard {
    /// Shows that there is something under the pointer, or what the keyboard has reached.
    enum Marking { case hovered, focused }

    private static let fading = 0.18
    /// From the first new block to the last one.
    private static let longestDelay = 0.24
    private static let motion = CAMediaTimingFunction(controlPoints: 0.2, 0.9, 0.25, 1)

    let root = CALayer()
    /// In points of the view that shows it.
    private(set) var frame = CGRect.zero
    /// Whether the original shows, although there are translations.
    var showsOriginal = false { didSet { if showsOriginal != oldValue { showWords() } } }

    private let pixels: CGSize
    /// The picture has round corners of its own.
    private let isShaped: Bool
    private let clip = CALayer()
    private let glows = CALayer()
    private let words = CALayer()
    private let markers = [CAShapeLayer(), CAShapeLayer()]
    private var marked: [CGRect?] = [nil, nil]
    private let light = ReadingLight()
    private var patches: [Int: CALayer] = [:]
    private var glowing: [Int: CALayer] = [:]

    /// `pixels` are those of the original. The picture that is shown may have fewer.
    init(_ picture: Bitmap, pixels: CGSize, isShaped: Bool) {
        self.pixels = pixels
        self.isShaped = isShaped
        let whole = CGRect(origin: .zero, size: pixels), above: [CALayer] = [glows, words] + (markers as [CALayer])
        for layer in [root, clip] + above {
            layer.bounds = whole
            layer.anchorPoint = .zero
        }
        clip.contents = picture.surface
        clip.contentsGravity = .resize
        clip.minificationFilter = .trilinear
        clip.masksToBounds = true
        clip.cornerCurve = .continuous
        root.addSublayer(clip)
        for layer in above { clip.addSublayer(layer) }
        root.shadowColor = .black
        root.shadowOpacity = 0
        paint()
    }

    func release() {
        root.removeFromSuperlayer()
        clip.contents = nil
        for patch in patches.values { patch.contents = nil }
        (patches, glowing) = ([:], [:])
    }

    // MARK: Place

    private var zoom: CGFloat { max(frame.width / max(pixels.width, 1), 0.0001) }

    /// Where it is at this very moment, also in the middle of a movement.
    var visibleFrame: CGRect {
        let layer = root.presentation() ?? root, scale = layer.transform.m11
        return CGRect(x: layer.position.x, y: layer.position.y, width: pixels.width * scale, height: pixels.height * scale)
    }

    /// `start` is where the movement begins. Nothing moves without seconds. `cornerRadius` is in points of the view.
    func move(
        from start: CGRect, to end: CGRect, cornerRadius: CGFloat, hasShadow: Bool, fadesShadow: Bool = false, seconds: CFTimeInterval
    ) {
        let oldRadius = (clip.presentation() ?? clip).cornerRadius, oldShadow = (root.presentation() ?? root).shadowOpacity
        frame = end
        let radius = cornerRadius / zoom, shadow = OutputLook.Shadow.system
        withoutAnimation {
            root.position = end.origin
            root.transform = CATransform3DMakeScale(zoom, zoom, 1)
            clip.cornerRadius = isShaped ? 0 : radius
            root.shadowPath = RoundedPath.path(CGRect(origin: .zero, size: pixels), radius: radius)
            root.shadowRadius = CGFloat(shadow.sigma) / zoom
            root.shadowOffset = CGSize(width: 0, height: CGFloat(shadow.offsetY) / zoom)
            root.shadowOpacity = hasShadow ? 0.5 : 0
            showMarkers()
        }
        root.removeAnimation(forKey: "move")
        clip.removeAnimation(forKey: "move")
        guard seconds > 0 else { return }
        let scale = start.width / max(pixels.width, 1)
        let position = animation("position", from: NSValue(point: start.origin))
        let transform = animation("transform", from: NSValue(caTransform3D: CATransform3DMakeScale(scale, scale, 1)))
        let all = CAAnimationGroup()
        all.animations = [position, transform] + (fadesShadow ? [animation("shadowOpacity", from: oldShadow)] : [])
        let corners = animation("cornerRadius", from: oldRadius)
        for part in [all, corners] as [CAAnimation] {
            part.duration = seconds
            part.timingFunction = Self.motion
        }
        root.add(all, forKey: "move")
        clip.add(corners, forKey: "move")
    }

    private func animation(_ key: String, from value: Any) -> CABasicAnimation {
        let animation = CABasicAnimation(keyPath: key)
        animation.fromValue = value
        return animation
    }

    /// A point of the view in pixels of the picture. Nil beside of it.
    func pixel(at point: CGPoint) -> CGPoint? {
        guard frame.contains(point) else { return nil }
        return CGPoint(x: (point.x - frame.minX) / zoom, y: (point.y - frame.minY) / zoom)
    }

    /// Where pixels of the picture are in the view.
    func area(of place: CGRect) -> CGRect {
        CGRect(x: frame.minX + place.minX * zoom, y: frame.minY + place.minY * zoom, width: place.width * zoom, height: place.height * zoom)
    }

    // MARK: Reading

    func setReading(_ isReading: Bool, isCalm: Bool) {
        if !isReading { light.end(isCalm: isCalm) } else if !isCalm { light.begin(in: clip) }
    }

    /// Lights up the places of texts that are going to be translated, very faintly.
    func glow(_ blocks: [PageBlock], isCalm: Bool) {
        fade(out: Array(glowing.values), after: 0, isCalm: isCalm)
        glowing = [:]
        let color = NSColor.controlAccentColor.withAlphaComponent(0.13).cgColor
        withoutAnimation {
            for block in blocks {
                let layer = CAShapeLayer(), path = CGMutablePath()
                for line in block.lines {
                    let air = 0.12 * min(line.width, line.height), shape = line.insetBy(dx: -2 * air, dy: -air)
                    let radius = min(3 * air, shape.width / 2, shape.height / 2)
                    path.addRoundedRect(in: shape, cornerWidth: radius, cornerHeight: radius)
                }
                layer.path = path
                layer.fillColor = color
                glows.addSublayer(layer)
                glowing[block.id] = layer
            }
        }
        guard !isCalm else { return }
        for layer in glowing.values { fade(in: layer, after: 0) }
    }

    /// Nothing more is going to come.
    func endGlow(isCalm: Bool) {
        fade(out: Array(glowing.values), after: 0, isCalm: isCalm)
        glowing = [:]
    }

    // MARK: Words

    /// Puts translations over the original, one after the other, or takes them away again. Those that were there before go
    /// at the same time as the new ones come, so that the original never shines through.
    func show(_ changes: [(id: Int, words: PictureTranslation.Words?)], isCalm: Bool) {
        let step = min(0.03, Self.longestDelay / Double(max(changes.count - 1, 1)))
        for (index, change) in changes.enumerated() {
            let old = patches.removeValue(forKey: change.id), delay = old == nil ? Double(index) * step : 0
            if let new = change.words.flatMap({ patch($0) }) {
                withoutAnimation { words.addSublayer(new) }
                patches[change.id] = new
                if !isCalm { fade(in: new, after: delay, isExchange: old != nil) }
            }
            if let old { fade(out: [old], after: 0, isExchange: patches[change.id] != nil, isCalm: isCalm) }
            if let glow = glowing.removeValue(forKey: change.id) { fade(out: [glow], after: delay, isCalm: isCalm) }
        }
    }

    private func patch(_ words: PictureTranslation.Words) -> CALayer? {
        let area = words.block.area, place = words.block.place, size = words.atlas.size
        guard !area.isEmpty else { return nil }
        let layer = CALayer()
        layer.contents = words.atlas.surface
        layer.contentsRect = CGRect(
            x: place.minX / size.width, y: place.minY / size.height, width: place.width / size.width, height: place.height / size.height)
        layer.minificationFilter = .trilinear
        layer.frame = area
        return layer
    }

    private func showWords() {
        withoutAnimation {
            words.isHidden = showsOriginal
            glows.isHidden = showsOriginal
        }
    }

    // MARK: Fading

    private func fade(in layer: CALayer, after delay: CFTimeInterval, isExchange: Bool = false) {
        let fade = CAKeyframeAnimation(keyPath: "opacity")
        // What is exchanged is there a little earlier than the old one is gone.
        fade.values = [0, 1, 1]
        fade.keyTimes = [0, isExchange ? 0.7 : 1, 1]
        fade.duration = Self.fading
        fade.beginTime = layer.convertTime(CACurrentMediaTime(), from: nil) + delay
        fade.fillMode = .backwards
        layer.add(fade, forKey: "fade")
    }

    /// The layers are gone afterwards, and with them their pictures.
    private func fade(out layers: [CALayer], after delay: CFTimeInterval, isExchange: Bool = false, isCalm: Bool) {
        guard !layers.isEmpty else { return }
        guard !isCalm else { return layers.forEach { $0.removeFromSuperlayer() } }
        CATransaction.begin()
        CATransaction.setCompletionBlock { layers.forEach { $0.removeFromSuperlayer() } }
        for layer in layers {
            let fade = CAKeyframeAnimation(keyPath: "opacity"), shown = (layer.presentation() ?? layer).opacity
            fade.values = [shown, shown, 0]
            fade.keyTimes = [0, isExchange ? 0.3 : 0, 1]
            fade.duration = Self.fading
            fade.beginTime = layer.convertTime(CACurrentMediaTime(), from: nil) + delay
            fade.fillMode = .both
            fade.isRemovedOnCompletion = false
            layer.add(fade, forKey: "fade")
        }
        CATransaction.commit()
    }

    // MARK: Marking

    /// In pixels of the picture.
    func mark(_ area: CGRect?, _ marking: Marking) {
        marked[marking == .hovered ? 0 : 1] = area
        withoutAnimation { showMarkers() }
    }

    private func showMarkers() {
        let isContrasting = NSWorkspace.shared.accessibilityDisplayShouldIncreaseContrast
        for (index, marker) in markers.enumerated() {
            marker.isHidden = marked[index] == nil
            guard let area = marked[index] else { continue }
            let air = 4 / zoom, shape = area.insetBy(dx: -air, dy: -air), radius = min(6 / zoom, shape.width / 2, shape.height / 2)
            marker.path = CGPath(roundedRect: shape, cornerWidth: radius, cornerHeight: radius, transform: nil)
            marker.lineWidth = (index == 0 ? 1 : 2) * (isContrasting ? 2 : 1) / zoom
        }
    }

    private func paint() {
        let accent = NSColor.controlAccentColor
        for (index, marker) in markers.enumerated() {
            marker.fillColor = accent.withAlphaComponent(index == 0 ? 0.07 : 0).cgColor
            marker.strokeColor = accent.withAlphaComponent(index == 0 ? 0.8 : 1).cgColor
            marker.isHidden = true
        }
    }

    private func withoutAnimation(_ work: () -> Void) {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        work()
        CATransaction.commit()
    }
}
