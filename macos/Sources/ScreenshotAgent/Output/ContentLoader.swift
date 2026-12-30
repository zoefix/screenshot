import AppKit
import Export
import ScreenshotCore
import ScreenshotKit

/// What was captured, and apart from it what was drawn on it, so that both can still be changed later.
nonisolated struct CapturedContent: Sendable {
    var original: ImageContent
    /// In desktop points.
    var marks: MarkDocument?
    /// The bundle identifiers of all apps in it, the most important one first.
    var apps: [String] = []

    func finished() throws -> ImageContent { try marks.map(original.flattened) ?? original }
}

/// Turns a decision into pixels.
nonisolated struct ContentLoader: Sendable {
    let source: any ScreenSource
    let options: CaptureOptions

    /// `withLight` is for those who write files that can hold it. It takes twice the memory of the picture.
    func load(_ selection: Selection, withLight: Bool = false) async throws -> CapturedContent {
        if let window = selection.window, let content = try await load(window, in: selection, withLight: withLight) {
            return CapturedContent(original: content, marks: selection.marks, apps: [selection.bundleID].compactMap(\.self))
        }
        return CapturedContent(original: try await area(of: selection, withLight: withLight), marks: selection.marks, apps: selection.apps)
    }

    /// Without the marks.
    func original(of selection: Selection) async throws -> ImageContent { try await load(selection).original }

    /// Everything in the area, also what is in front of a chosen window that has closed since.
    private func area(of selection: Selection, withLight: Bool) async throws -> ImageContent {
        // Displays that were not frozen are captured as they are now.
        let missing = selection.displays.filter { display in !selection.frames.contains { $0.display.id == display.id } }
        let frames = missing.isEmpty ? selection.frames : selection.frames + (try await source.capture(missing, options: options))
        return try content(of: selection.rect, in: frames, withLight: withLight)
    }

    private func load(_ window: WindowInfo, in selection: Selection, withLight: Bool) async throws -> ImageContent? {
        var options = options
        options.keepsLight = options.keepsLight && withLight
        do {
            let shot = try await source.capture(window: window.id, options: options)
            let region = PixelRect(x: 0, y: 0, width: shot.picture.width, height: shot.picture.height)
            let display = selection.displays.first?.id ?? CGMainDisplayID()
            return ImageContent(
                picture: shot.picture, light: shot.light.flatMap { BrightPicture($0, region: region) }, region: region, scale: shot.scale,
                origin: window.frame.origin, isShaped: true, display: display)
        } catch CaptureError.windowGone where !selection.frames.isEmpty {
            // Closed in the meantime, but the frozen picture still has it.
            return nil
        }
    }

    func content(of rect: CGRect, in frames: [Frame], withLight: Bool = false) throws -> ImageContent {
        let touched = frames.filter { !$0.display.frame.intersection(rect).isEmpty }
        guard let first = touched.first else { throw ExportError.nothingSelected }
        guard touched.count > 1 else {
            let area = first.display.pixels(of: rect.intersection(first.display.frame))
            guard area.width >= 1, area.height >= 1 else { throw ExportError.nothingSelected }
            let region = PixelRect(x: Int(area.minX), y: Int(area.minY), width: Int(area.width), height: Int(area.height))
            let origin = CGPoint(
                x: first.display.frame.minX + area.minX / first.display.scale, y: first.display.frame.minY + area.minY / first.display.scale)
            let light = withLight ? first.light.flatMap { BrightPicture($0, region: region) } : nil
            return ImageContent(
                picture: first.picture, light: light, region: region, scale: first.display.scale, origin: origin, display: first.display.id)
        }
        return try joined(rect, touched)
    }

    /// An area over several displays, at the resolution of the sharpest one.
    private func joined(_ rect: CGRect, _ frames: [Frame]) throws -> ImageContent {
        let sharpest = frames.max { $0.display.scale < $1.display.scale }!
        let scale = sharpest.display.scale
        let width = Int((rect.width * scale).rounded()), height = Int((rect.height * scale).rounded())
        guard let result = Bitmap(width: width, height: height, colorSpace: sharpest.picture.colorSpace) else { throw ExportError.memory }
        try result.write { bytes, stride in
            guard let context = CGContext(
                data: bytes, width: width, height: height, bitsPerComponent: 8, bytesPerRow: stride, space: result.colorSpace,
                bitmapInfo: Bitmap.info.rawValue) else { throw ExportError.memory }
            context.clear(CGRect(x: 0, y: 0, width: width, height: height))
            context.interpolationQuality = .high
            for frame in frames {
                let part = rect.intersection(frame.display.frame), pixels = frame.display.pixels(of: part)
                let region = PixelRect(x: Int(pixels.minX), y: Int(pixels.minY), width: Int(pixels.width), height: Int(pixels.height))
                guard region.width > 0, region.height > 0 else { continue }
                let target = CGRect(
                    x: (part.minX - rect.minX) * scale, y: CGFloat(height) - (part.maxY - rect.minY) * scale,
                    width: part.width * scale, height: part.height * scale)
                frame.picture.read(region) { image in
                    // The last row ends with its last pixel: what follows may lie outside of the surface.
                    let length = image.stride * (image.height - 1) + image.width * 4
                    guard let provider = CGDataProvider(dataInfo: nil, data: image.data, size: length, releaseData: { _, _, _ in }),
                          let drawing = CGImage(
                            width: image.width, height: image.height, bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: image.stride,
                            space: frame.picture.colorSpace, bitmapInfo: Bitmap.info, provider: provider, decode: nil,
                            shouldInterpolate: true, intent: .defaultIntent) else { return }
                    context.draw(drawing, in: target)
                }
            }
            context.flush()
        }
        return ImageContent(
            picture: result, region: PixelRect(x: 0, y: 0, width: width, height: height), scale: scale, origin: rect.origin,
            display: sharpest.display.id)
    }
}
