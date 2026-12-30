import AppKit
import Canvas
import ScreenshotCore
import ScreenshotKit

/// The backdrop, the shadow and the line of text around the image, drawn with the numbers that the finished image gets.
final class EditorSurround {
    /// Where everything is in the view.
    struct Place {
        /// The finished image with everything around it.
        var canvas: CGRect
        /// The captured part of it.
        var content: CGRect
        var cornerRadius: CGFloat
        /// Points of the view for each point of the finished image, and pixels of the screen.
        var zoom: CGFloat
        var density: CGFloat
    }

    private let backdrop = CAGradientLayer()
    private let shadow = CALayer()
    private let line = CALayer()
    /// What the line of text shows at the moment.
    private var watermark: Watermark?
    private var shown: (look: OutputLook, place: Place)?
    private var picture: BackdropPicture?
    /// What the picture is of, or is going to be of.
    private var source: Backdrop?
    private var loading: Task<Void, Never>?

    func install(in layer: CALayer) {
        backdrop.contentsGravity = .resizeAspectFill
        backdrop.masksToBounds = true
        shadow.shadowColor = .black
        for sublayer in [backdrop, shadow, line] { layer.addSublayer(sublayer) }
    }

    func show(_ look: OutputLook, at place: Place) {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        defer { CATransaction.commit() }
        shown = (look: look, place: place)
        backdrop.isHidden = look.backdrop == nil
        backdrop.frame = place.canvas
        showPicture(look.backdrop)
        if case .gradient(let stops, let angle) = look.backdrop {
            let (start, end) = Self.ends(of: angle, on: place.canvas.size)
            backdrop.colors = (stops.count == 1 ? stops + stops : stops).map { $0.color.cgColor }
            backdrop.locations = stops.count == 1 ? nil : stops.map { $0.position as NSNumber }
            backdrop.startPoint = start
            backdrop.endPoint = end
        }
        showLine()
        shadow.isHidden = look.shadow == nil
        guard let cast = look.shadow else { return }
        shadow.frame = place.content
        shadow.shadowPath = RoundedPath.path(CGRect(origin: .zero, size: place.content.size), radius: place.cornerRadius)
        shadow.shadowRadius = cast.sigma * place.zoom
        shadow.shadowOffset = CGSize(width: 0, height: cast.offsetY * place.zoom)
        shadow.shadowOpacity = Float(cast.opacity)
    }

    func release() {
        shown = nil
        showPicture(nil)
        line.contents = nil
    }

    private func showLine() {
        guard let (look, place) = shown else { return }
        let size = CGSize(width: place.content.width / place.zoom, height: place.content.height / place.zoom)
        let new = look.line(around: size, density: place.density, on: picture)
        line.isHidden = new == nil
        guard let new else { return }
        if new != watermark || line.contents == nil {
            watermark = new
            line.contents = new.picture()?.surface
        }
        let pixel = place.zoom / place.density
        line.frame = CGRect(
            x: place.canvas.minX + CGFloat(new.area.x) * pixel, y: place.canvas.minY + CGFloat(new.area.y) * pixel,
            width: CGFloat(new.area.width) * pixel, height: CGFloat(new.area.height) * pixel)
    }

    /// The first and the last color meet corners of the image, whatever its size.
    private static func ends(of angle: Double, on size: CGSize) -> (CGPoint, CGPoint) {
        let radians = angle * .pi / 180, direction = CGPoint(x: cos(radians), y: sin(radians))
        let reach = (abs(size.width * direction.x) + abs(size.height * direction.y)) / 2
        let offset = CGPoint(x: direction.x * reach / max(size.width, 1), y: direction.y * reach / max(size.height, 1))
        return (CGPoint(x: 0.5 - offset.x, y: 0.5 - offset.y), CGPoint(x: 0.5 + offset.x, y: 0.5 + offset.y))
    }

    /// Nil and colors take it away.
    private func showPicture(_ wanted: Backdrop?) {
        guard let wanted, wanted.isPicture else {
            loading?.cancel()
            loading = nil
            source = nil
            picture = nil
            backdrop.contents = nil
            backdrop.backgroundColor = nil
            return
        }
        backdrop.colors = nil
        // What the finished image gets when the picture cannot be read.
        backdrop.backgroundColor = Backdrop.missing.cgColor
        guard wanted != source else { return }
        source = wanted
        loading?.cancel()
        loading = Task { [weak self] in
            let picture = await BackdropPicture.load(wanted)
            guard !Task.isCancelled, let self else { return }
            self.picture = picture
            backdrop.contents = picture?.image
            // Only now somebody knows whether it has to be black or white.
            showLine()
        }
    }
}

/// Darkens what is about to be cut off.
nonisolated final class CropOverlay: CALayer {
    private let shade = CAShapeLayer()
    private let grid = CAShapeLayer()
    private let outline = CAShapeLayer()
    private let corners = CAShapeLayer()

    override init() {
        super.init()
        shade.fillRule = .evenOdd
        shade.fillColor = CGColor(gray: 0, alpha: 0.5)
        for (layer, width, opacity) in [(grid, 0.5, 0.45), (outline, 1, 0.9), (corners, 4, 1)] {
            layer.fillColor = nil
            layer.strokeColor = .white
            layer.lineWidth = width
            layer.opacity = Float(opacity)
        }
        corners.shadowOpacity = 0.4
        corners.shadowRadius = 2
        corners.shadowOffset = .zero
        for layer in [shade, grid, outline, corners] { addSublayer(layer) }
        isHidden = true
    }

    override init(layer: Any) { super.init(layer: layer) }
    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    /// `area` is what remains, nil when nobody is cropping.
    func show(_ area: CGRect?, in whole: CGRect) {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        defer { CATransaction.commit() }
        isHidden = area == nil
        guard let area else { return }
        let dark = CGMutablePath()
        dark.addRect(whole)
        dark.addRect(area)
        shade.path = dark
        outline.path = CGPath(rect: area, transform: nil)
        let thirds = CGMutablePath()
        for part in [1, 2] {
            let x = area.minX + area.width * CGFloat(part) / 3, y = area.minY + area.height * CGFloat(part) / 3
            thirds.addLines(between: [CGPoint(x: x, y: area.minY), CGPoint(x: x, y: area.maxY)])
            thirds.addLines(between: [CGPoint(x: area.minX, y: y), CGPoint(x: area.maxX, y: y)])
        }
        grid.path = thirds
        corners.path = brackets(area.insetBy(dx: -1.5, dy: -1.5))
    }

    /// Angles in the corners and short bars in the middle of the sides, which is where people drag.
    private func brackets(_ area: CGRect) -> CGPath {
        let path = CGMutablePath(), length = min(20, area.width / 3, area.height / 3)
        for (x, y, dx, dy) in [
            (area.minX, area.minY, 1.0, 1.0), (area.maxX, area.minY, -1.0, 1.0), (area.maxX, area.maxY, -1.0, -1.0),
            (area.minX, area.maxY, 1.0, -1.0),
        ] {
            path.addLines(between: [CGPoint(x: x + length * dx, y: y), CGPoint(x: x, y: y), CGPoint(x: x, y: y + length * dy)])
        }
        for y in [area.minY, area.maxY] {
            path.addLines(between: [CGPoint(x: area.midX - length / 2, y: y), CGPoint(x: area.midX + length / 2, y: y)])
        }
        for x in [area.minX, area.maxX] {
            path.addLines(between: [CGPoint(x: x, y: area.midY - length / 2), CGPoint(x: x, y: area.midY + length / 2)])
        }
        return path
    }
}
