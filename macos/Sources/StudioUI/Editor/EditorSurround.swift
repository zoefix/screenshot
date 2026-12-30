import AppKit
import Canvas
import ScreenshotKit

/// The backdrop and the shadow around the image, drawn with the numbers that the finished image gets.
final class EditorSurround {
    private let backdrop = CAGradientLayer()
    private let shadow = CALayer()
    private var wallpaper: Task<Void, Never>?
    private var hasWallpaper = false

    func install(in layer: CALayer) {
        backdrop.contentsGravity = .resizeAspectFill
        backdrop.masksToBounds = true
        shadow.shadowColor = .black
        for sublayer in [backdrop, shadow] { layer.addSublayer(sublayer) }
    }

    /// `canvas` is the finished image with everything around it, `content` the captured part of it.
    func show(_ look: OutputLook, canvas: CGRect, content: CGRect, cornerRadius: CGFloat, zoom: CGFloat) {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        defer { CATransaction.commit() }
        backdrop.isHidden = look.backdrop == nil
        backdrop.frame = canvas
        switch look.backdrop {
        case .gradient(let stops, let angle):
            showWallpaper(false)
            let (start, end) = Self.ends(of: angle, on: canvas.size)
            backdrop.colors = (stops.count == 1 ? stops + stops : stops).map { $0.color.cgColor }
            backdrop.locations = stops.count == 1 ? nil : stops.map { $0.position as NSNumber }
            backdrop.startPoint = start
            backdrop.endPoint = end
        case .wallpaper: showWallpaper(true)
        case nil: showWallpaper(false)
        }
        shadow.isHidden = look.shadow == nil
        guard let cast = look.shadow else { return }
        shadow.frame = content
        shadow.shadowPath = RoundedPath.path(CGRect(origin: .zero, size: content.size), radius: cornerRadius)
        shadow.shadowRadius = cast.sigma * zoom
        shadow.shadowOffset = CGSize(width: 0, height: cast.offsetY * zoom)
        shadow.shadowOpacity = Float(cast.opacity)
    }

    func release() {
        wallpaper?.cancel()
        backdrop.contents = nil
    }

    /// The first and the last color meet corners of the image, whatever its size.
    private static func ends(of angle: Double, on size: CGSize) -> (CGPoint, CGPoint) {
        let radians = angle * .pi / 180, direction = CGPoint(x: cos(radians), y: sin(radians))
        let reach = (abs(size.width * direction.x) + abs(size.height * direction.y)) / 2
        let offset = CGPoint(x: direction.x * reach / max(size.width, 1), y: direction.y * reach / max(size.height, 1))
        return (CGPoint(x: 0.5 - offset.x, y: 0.5 - offset.y), CGPoint(x: 0.5 + offset.x, y: 0.5 + offset.y))
    }

    private func showWallpaper(_ isShown: Bool) {
        guard isShown else {
            wallpaper?.cancel()
            wallpaper = nil
            hasWallpaper = false
            backdrop.contents = nil
            backdrop.backgroundColor = nil
            return
        }
        backdrop.colors = nil
        // What the finished image gets when the picture cannot be read.
        backdrop.backgroundColor = RGB(hex: 0x3A3D46).cgColor
        guard !hasWallpaper else { return }
        hasWallpaper = true
        wallpaper = Task { [weak self] in
            guard let screen = NSScreen.main, let file = NSWorkspace.shared.desktopImageURL(for: screen) else { return }
            let image = await DesktopPicture.load(file)
            guard !Task.isCancelled else { return }
            self?.backdrop.contents = image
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
