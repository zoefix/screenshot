import AppKit
import ScreenshotCore
import ScreenshotKit

/// Shows marks above an image as layers. Only what has changed is built again, so drawing stays light on any display.
public final class MarkStage {
    /// The part of the document that is visible, in its own coordinates. Add it to a flipped view.
    public let content = CALayer()
    /// Outline and handles of the selected mark. May reach beyond the content, so it goes above it.
    public let decoration = CALayer()

    /// A highlight darkens the picture below it. Where nothing is known about that, it has only so much of its color.
    private static let thinHighlight: Float = 0.42

    private struct Item {
        /// Of the mark, and of everything below that has an influence on what it looks like.
        let revisions: [UInt64]
        let layer: CALayer
        /// The finished pixels of a redaction, and where they are.
        var covered: (bitmap: Bitmap, area: CGRect)?
    }

    private let base = BitmapLayer(), redactions = CALayer(), highlights = CALayer(), veil = CAShapeLayer(), normal = CALayer()
    private let outline = CAShapeLayer()
    private var handles: [CALayer] = []
    private var items: [UInt64: Item] = [:]
    private var redactionState: [UInt64] = []
    private var background: MarkBackground?
    private var zoom: CGFloat = 1
    /// Pixels of the screen per point of the document, for which the layers have been built.
    private var resolution: CGFloat = 2
    /// How long a mark takes to go away, in seconds. Usually it is gone at once.
    public var fadeOut = 0.0
    /// The mark whose text is being typed. Its editor shows the text, everything else about the mark stays.
    public var hidden: UInt64? { didSet { if hidden != oldValue { applyHidden() } } }

    public init() {
        content.masksToBounds = true
        content.cornerCurve = .continuous
        veil.fillColor = .black
        for layer in [base, redactions, highlights, veil, normal] { content.addSublayer(layer) }
        outline.fillColor = nil
        outline.strokeColor = NSColor.controlAccentColor.cgColor
        outline.lineWidth = 1.5
        decoration.addSublayer(outline)
    }

    /// `area` is what to show, in the coordinates of the document; `frame` is where in the view. While the zoom keeps
    /// changing, the marks may be a little soft: they are drawn again once `isSettled`.
    public func show(
        _ background: MarkBackground?, area: CGRect, in frame: CGRect, cornerRadius: CGFloat, contentsScale: CGFloat, isSettled: Bool = true
    ) {
        zoom = area.width > 0 ? frame.width / area.width : 1
        let sharp = isSettled ? contentsScale * zoom : resolution
        let isNew = background?.bitmap !== self.background?.bitmap || background?.origin != self.background?.origin || sharp != resolution
        self.background = background
        resolution = sharp
        withoutAnimation {
            // Points of the document are the unit inside; the zoom happens once, at the top.
            content.bounds = area
            content.anchorPoint = .zero
            content.position = frame.origin
            content.transform = CATransform3DMakeScale(zoom, zoom, 1)
            content.cornerRadius = cornerRadius / zoom
            decoration.bounds = CGRect(origin: area.origin, size: frame.size)
            decoration.anchorPoint = .zero
            decoration.position = frame.origin
            veil.frame = area
            veil.bounds = area
            base.show(background?.bitmap)
            base.frame = background?.frame ?? .zero
        }
        if isNew { forget() }
    }

    public func update(_ document: MarkDocument) {
        withoutAnimation {
            let marks = document.marks()
            updateRedactions(marks.filter { $0.level == .redaction })
            updateHighlights(marks.filter { $0.level == .highlight })
            updateOthers(marks.filter { $0.level == .normal })
            let known = Set(marks.map(\.id))
            for id in items.keys where !known.contains(id) { if let item = items.removeValue(forKey: id) { dismiss(item.layer) } }
            updateVeil(document.veil())
            updateSelection(document.selection())
            applyHidden()
        }
    }

    public func release() {
        content.removeFromSuperlayer()
        decoration.removeFromSuperlayer()
        base.show(nil)
        background = nil
        forget()
    }

    // MARK: Marks

    private func dismiss(_ layer: CALayer) {
        guard fadeOut > 0 else { return layer.removeFromSuperlayer() }
        // To the end of the list: the order of those that stay is that of their marks.
        layer.superlayer?.addSublayer(layer)
        let fade = CABasicAnimation(keyPath: "opacity")
        fade.fromValue = layer.opacity
        fade.duration = fadeOut
        CATransaction.begin()
        CATransaction.setCompletionBlock { layer.removeFromSuperlayer() }
        layer.opacity = 0
        layer.add(fade, forKey: "fade")
        CATransaction.commit()
    }

    private func forget() {
        items.values.forEach { $0.layer.removeFromSuperlayer() }
        items = [:]
        redactionState = []
    }

    private func updateOthers(_ marks: [MarkPicture]) {
        for (index, mark) in marks.enumerated() {
            update(mark, [mark.revision], at: index, in: normal) {
                let layer = CALayer()
                mark.commands.compactMap(self.layer(for:)).forEach(layer.addSublayer)
                return layer
            }
        }
    }

    /// Text has to stay readable below a highlight, which layers cannot do reliably. So each of them shows finished pixels.
    private func updateHighlights(_ marks: [MarkPicture]) {
        for (index, mark) in marks.enumerated() {
            let below = marks[..<index].filter { $0.area.rect.intersects(mark.area.rect) }
            update(mark, redactionState + below.map(\.revision) + [mark.revision], at: index, in: highlights) {
                let layer = CALayer()
                if let (bitmap, place) = picture(of: mark.area.rect, with: below + [mark]) {
                    layer.frame = place
                    layer.contents = bitmap.surface
                } else if background == nil {
                    mark.commands.compactMap(self.layer(for:)).forEach(layer.addSublayer)
                    layer.opacity = Self.thinHighlight
                }
                return layer
            }
        }
    }

    /// Builds the layer of a mark again only if something about it has changed.
    private func update(_ mark: MarkPicture, _ revisions: [UInt64], at index: Int, in group: CALayer, _ build: () -> CALayer) {
        if items[mark.id]?.revisions != revisions {
            items[mark.id]?.layer.removeFromSuperlayer()
            items[mark.id] = Item(revisions: revisions, layer: build())
        }
        guard let layer = items[mark.id]?.layer, layer.superlayer !== group || group.sublayers?.firstIndex(of: layer) != index else { return }
        group.insertSublayer(layer, at: UInt32(index))
    }

    /// A part of the image with everything covered that is to be covered, and with some highlights.
    private func picture(of area: CGRect, with marks: [MarkPicture]) -> (bitmap: Bitmap, area: CGRect)? {
        guard let background, let pixels = background.pixels(of: area) else { return nil }
        let place = background.area(of: pixels)
        guard let bitmap = covering(pixels, place, items.values.compactMap(\.covered).filter { $0.area.intersects(place) }),
              (try? MarkPainter.paint(marks, on: MarkBackground(bitmap: bitmap, origin: place.origin, scale: background.scale))) != nil
        else { return nil }
        return (bitmap, place)
    }

    private func updateRedactions(_ marks: [MarkPicture]) {
        let state = marks.map(\.revision)
        for (index, mark) in marks.enumerated() where items[mark.id]?.revisions != [mark.revision] {
            items[mark.id]?.layer.removeFromSuperlayer()
            var item = Item(revisions: [mark.revision], layer: CALayer())
            if let command = mark.commands.first, let covered = cover(command) {
                item.layer.frame = covered.area
                item.layer.contents = covered.bitmap.surface
                item.covered = covered
            }
            items[mark.id] = item
            redactions.insertSublayer(item.layer, at: UInt32(index))
        }
        guard state != redactionState else { return }
        redactionState = state
        // A lens may show what has just been covered.
        for (id, item) in items where item.layer.sublayers?.contains(where: { $0 is LensLayer }) == true {
            items.removeValue(forKey: id)
            item.layer.removeFromSuperlayer()
        }
    }

    private func cover(_ command: MarkCommand) -> (bitmap: Bitmap, area: CGRect)? {
        guard case .redact(let area, let mode, let strength, let seed, let color) = command, let background,
              let pixels = background.pixels(of: area.rect), let bitmap = background.bitmap.copy(pixels) else { return nil }
        let redaction = Redaction(mode, strength: strength, scale: background.scale, seed: seed, color: color)
        let place = background.area(of: pixels)
        let own = MarkBackground(bitmap: bitmap, origin: place.origin, scale: background.scale)
        // Rather nothing at all than something that only looks covered.
        guard (try? MarkPainter.redact(own, place, redaction)) != nil else { return nil }
        return (bitmap, place)
    }

    private func layer(for command: MarkCommand) -> CALayer? {
        switch command {
        case .fill(let path, let color, let opacity, _, let shadow):
            let layer = shape(path, shadow)
            layer.fillColor = .mark(color, opacity: opacity)
            return layer
        case .stroke(let path, let color, let opacity, let width, let round, _, let shadow):
            let layer = shape(path, shadow)
            layer.fillColor = nil
            layer.strokeColor = .mark(color, opacity: opacity)
            layer.lineWidth = width
            layer.lineCap = round ? .round : .butt
            return layer
        case .text(let area, let text, let size, let color, let alignment, let shadow):
            let layer = TextLayer(text: text, size: size, color: color, alignment: alignment)
            layer.frame = area.rect
            layer.contentsScale = resolution
            if shadow { addShadow(to: layer) }
            layer.setNeedsDisplay()
            return layer
        case .magnify(let from, let to): return lens(from.rect, to.rect)
        case .redact: return nil
        }
    }

    private func shape(_ path: MarkPath, _ shadow: Bool) -> CAShapeLayer {
        let layer = CAShapeLayer()
        layer.path = path.cgPath
        layer.fillRule = path.evenOdd ? .evenOdd : .nonZero
        layer.lineJoin = .round
        layer.contentsScale = resolution
        if shadow { addShadow(to: layer) }
        return layer
    }

    private func addShadow(to layer: CALayer) {
        layer.shadowColor = .black
        layer.shadowOpacity = Float(MarkShadow.opacity)
        layer.shadowRadius = MarkShadow.sigma
        layer.shadowOffset = CGSize(width: 0, height: MarkShadow.offset)
    }

    private func lens(_ from: CGRect, _ to: CGRect) -> CALayer? {
        guard let background, let pixels = background.pixels(of: from) else { return nil }
        let seen = background.area(of: pixels), zoom = to.width / max(from.width, 0.001)
        let layer = LensLayer()
        layer.frame = to
        layer.cornerRadius = to.width / 2
        layer.masksToBounds = true
        let picture = CALayer()
        picture.frame = CGRect(
            x: (seen.minX - from.minX) * zoom, y: (seen.minY - from.minY) * zoom, width: seen.width * zoom, height: seen.height * zoom)
        picture.contents = covering(pixels, seen, items.values.compactMap(\.covered).filter { $0.area.intersects(seen) })?.surface
        layer.addSublayer(picture)
        return layer
    }

    /// A part of the image with everything covered that lies in it.
    private func covering(_ pixels: PixelRect, _ area: CGRect, _ covered: [(bitmap: Bitmap, area: CGRect)]) -> Bitmap? {
        guard let background, let result = background.bitmap.copy(pixels) else { return nil }
        guard !covered.isEmpty else { return result }
        result.write { bytes, stride in
            guard let context = CGContext(
                data: bytes, width: result.width, height: result.height, bitsPerComponent: 8, bytesPerRow: stride, space: result.colorSpace,
                bitmapInfo: Bitmap.info.rawValue) else { return }
            context.scaleBy(x: background.scale, y: background.scale)
            for (bitmap, place) in covered {
                guard let image = bitmap.image() else { continue }
                context.draw(image, in: CGRect(x: place.minX - area.minX, y: area.maxY - place.maxY, width: place.width, height: place.height))
            }
            context.flush()
        }
        return result
    }

    private func updateVeil(_ shown: MarkVeil?) {
        veil.isHidden = shown == nil
        guard let shown else { return }
        veil.path = shown.path(in: content.bounds.insetBy(dx: -1, dy: -1))
        veil.opacity = Float(shown.opacity)
    }

    private func applyHidden() {
        for (id, item) in items {
            for layer in item.layer.sublayers ?? [] where layer is TextLayer { layer.isHidden = id == hidden }
        }
    }

    // MARK: Selection

    private func updateSelection(_ selection: MarkSelection?) {
        let selection = selection.flatMap { $0.id == hidden ? nil : $0 }
        let origin = decoration.bounds.origin
        func place(_ point: CGPoint) -> CGPoint {
            CGPoint(x: origin.x + (point.x - origin.x) * zoom, y: origin.y + (point.y - origin.y) * zoom)
        }
        // Marks without handles get an outline, or nobody could tell that they are selected.
        outline.isHidden = selection?.handles.isEmpty != true
        if let area = selection?.area.rect {
            let corner = place(area.origin), size = CGSize(width: area.width * zoom, height: area.height * zoom)
            outline.path = CGPath(rect: CGRect(origin: corner, size: size).insetBy(dx: -4, dy: -4), transform: nil)
        }
        let points = selection?.handles.map { place($0.position.cgPoint) } ?? []
        while handles.count < points.count { handles.append(makeHandle()) }
        for (index, handle) in handles.enumerated() {
            handle.isHidden = index >= points.count
            if index < points.count { handle.position = points[index] }
        }
    }

    private func makeHandle() -> CALayer {
        let handle = CALayer()
        handle.bounds = CGRect(x: 0, y: 0, width: 9, height: 9)
        handle.cornerRadius = 4.5
        handle.backgroundColor = .white
        handle.borderColor = NSColor.controlAccentColor.cgColor
        handle.borderWidth = 1.5
        handle.shadowOpacity = 0.35
        handle.shadowRadius = 1.5
        handle.shadowOffset = CGSize(width: 0, height: 0.5)
        decoration.addSublayer(handle)
        return handle
    }

    private func withoutAnimation(_ body: () -> Void) {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        body()
        CATransaction.commit()
    }
}

/// Marks a layer whose picture depends on the redactions below it.
private nonisolated final class LensLayer: CALayer {}

private nonisolated final class TextLayer: CALayer {
    private let text: String
    private let size: CGFloat
    private let color: UInt32
    private let alignment: MarkAlignment

    init(text: String, size: CGFloat, color: UInt32, alignment: MarkAlignment) {
        self.text = text
        self.size = size
        self.color = color
        self.alignment = alignment
        super.init()
        isOpaque = false
    }

    /// Core Animation copies layers for what is on screen.
    override init(layer: Any) {
        let other = layer as? TextLayer
        text = other?.text ?? ""
        size = other?.size ?? 12
        color = other?.color ?? 0
        alignment = other?.alignment ?? .leading
        super.init(layer: layer)
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    override func draw(in context: CGContext) {
        NSGraphicsContext.saveGraphicsState()
        defer { NSGraphicsContext.restoreGraphicsState() }
        // The layer belongs to a flipped view, but its own context is not flipped.
        if !contentsAreFlipped() {
            context.translateBy(x: 0, y: bounds.height)
            context.scaleBy(x: 1, y: -1)
        }
        NSGraphicsContext.current = NSGraphicsContext(cgContext: context, flipped: true)
        TextDrawing.draw(text, in: bounds, size: size, color: color, alignment: alignment)
    }
}
