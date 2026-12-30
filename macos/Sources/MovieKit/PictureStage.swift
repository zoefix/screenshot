import CoreGraphics
import CoreVideo
import ScreenshotCore
import ScreenshotKit

/// Puts round corners, a shadow, a backdrop and a line of text around every picture of a movie. All of that stays the same from
/// picture to picture, so it is drawn only once.
final class PictureStage {
    /// Where the four corners of the picture are cut off, as the opacity of each pixel.
    private struct Corner {
        /// In the picture.
        let x: Int
        let y: Int
        let side: Int
        let opacity: [UInt8]
    }

    private let scaler: PictureScaler
    private let canvas: Bitmap
    private let corners: [Corner]
    /// Where the picture is on the canvas.
    private let place: PixelRect
    private let pool: CVPixelBufferPool

    /// The size of a picture with everything around it.
    static func size(of picture: (width: Int, height: Int), _ look: OutputLook, scale: Double) -> (width: Int, height: Int) {
        let padding = padding(around: picture, look, scale: scale)
        return (
            picture.width + pixels(padding.left, scale) + pixels(padding.right, scale),
            picture.height + pixels(padding.top, scale) + pixels(padding.bottom, scale))
    }

    private static func padding(around picture: (width: Int, height: Int), _ look: OutputLook, scale: Double) -> OutputLook.Padding {
        look.padding(around: CGSize(width: Double(picture.width) / scale, height: Double(picture.height) / scale), scale: scale)
    }

    /// `picture` is the size of what is left of the source, and `size` that of the result with everything around it. `wallpaper` is the
    /// picture behind it, if the look has one. Without a backdrop everything around the picture stays transparent, or gets white.
    init(
        picture: (width: Int, height: Int), crop: CGRect?, look: OutputLook, scale: Double, wallpaper: Bitmap?, size: (width: Int, height: Int),
        isOpaque: Bool
    ) throws {
        guard (0.1...10).contains(scale), size.width >= 2, size.height >= 2 else { throw MovieError.badInput }
        // Found out at full size, because the ratio depends on it.
        let padding = Self.padding(around: picture, look, scale: scale)
        let factor = Double(size.width) / Double(Self.size(of: picture, look, scale: scale).width), scale = scale * factor
        let left = Self.pixels(padding.left, scale), top = Self.pixels(padding.top, scale)
        let width = min(max(Int((Double(picture.width) * factor).rounded()), 2), size.width - left)
        let height = min(max(Int((Double(picture.height) * factor).rounded()), 2), size.height - top)
        guard width >= 2, height >= 2, let sRGB = CGColorSpace(name: CGColorSpace.sRGB) else { throw MovieError.badInput }
        place = PixelRect(x: left, y: top, width: width, height: height)
        scaler = try PictureScaler(width: width, height: height, pixelFormat: kCVPixelFormatType_32BGRA, crop: crop)

        let points = CGSize(width: Double(width) / scale, height: Double(height) / scale), radius = look.cornerRadius(forContent: points)
        // Whatever rounding has taken away or added goes to the right and to the bottom.
        var drawn = Look(
            scale: scale, cornerRadius: radius, contentIsShaped: true, shadowSigma: look.shadow?.sigma ?? 0, shadowOffsetY: look.shadow?.offsetY ?? 0,
            shadowOpacity: look.shadow?.opacity ?? 0, paddingTop: Double(top) / scale, paddingLeft: Double(left) / scale,
            paddingBottom: Double(size.height - top - height) / scale, paddingRight: Double(size.width - left - width) / scale)
        guard let empty = Bitmap(width: width, height: height, colorSpace: sRGB), let canvas = Bitmap(width: size.width, height: size.height, colorSpace: sRGB)
        else { throw MovieError.failed }
        _ = empty.write { bytes, stride in memset(bytes, 0, stride * height) }
        func draw() throws {
            try drawn.withWatermark(look.watermark, around: (width, height)) { drawn in
                try empty.read { image in
                    try canvas.write { try PixelCore.render(image, look: drawn, into: $0, width: size.width, height: size.height, stride: $1) }
                }
            }
        }
        if let backdrop = look.backdrop {
            drawn.stops = backdrop.stops
            drawn.gradientAngle = backdrop.angle
        } else if isOpaque {
            drawn.stops = [ColorStop(position: 0, red: 255, green: 255, blue: 255)]
        }
        if let wallpaper, look.backdrop?.isPicture == true {
            try wallpaper.read { image in
                drawn.backdrop = image
                try draw()
                drawn.backdrop = nil
            }
        } else {
            try draw()
        }
        self.canvas = canvas
        corners = try Self.corners(radius: radius * scale, look: Look(scale: scale, cornerRadius: radius), on: empty)

        var pool: CVPixelBufferPool?
        let attributes: [CFString: Any] = [
            kCVPixelBufferPixelFormatTypeKey: kCVPixelFormatType_32BGRA, kCVPixelBufferWidthKey: size.width, kCVPixelBufferHeightKey: size.height,
            kCVPixelBufferIOSurfacePropertiesKey: [:] as CFDictionary,
        ]
        CVPixelBufferPoolCreate(nil, nil, attributes as CFDictionary, &pool)
        guard let pool else { throw MovieError.failed }
        self.pool = pool
    }

    /// A new picture each time, which nobody touches any more.
    func staged(_ picture: CVPixelBuffer) throws -> CVPixelBuffer {
        let content = try scaler.scaled(picture)
        var made: CVPixelBuffer?
        CVPixelBufferPoolCreatePixelBuffer(nil, pool, &made)
        guard let result = made else { throw MovieError.failed }
        CVPixelBufferLockBaseAddress(content, .readOnly)
        CVPixelBufferLockBaseAddress(result, [])
        defer {
            CVPixelBufferUnlockBaseAddress(result, [])
            CVPixelBufferUnlockBaseAddress(content, .readOnly)
        }
        guard let source = CVPixelBufferGetBaseAddress(content), let target = CVPixelBufferGetBaseAddress(result) else { throw MovieError.failed }
        let sourceStride = CVPixelBufferGetBytesPerRow(content), targetStride = CVPixelBufferGetBytesPerRow(result)
        canvas.read { canvas in
            for y in 0..<canvas.height {
                let row = target + y * targetStride, behind = canvas.data + y * canvas.stride
                guard y >= place.y, y < place.y + place.height else {
                    memcpy(row, behind, canvas.width * 4)
                    continue
                }
                let right = place.x + place.width
                memcpy(row, behind, place.x * 4)
                memcpy(row + place.x * 4, source + (y - place.y) * sourceStride, place.width * 4)
                memcpy(row + right * 4, behind + right * 4, (canvas.width - right) * 4)
            }
            for corner in corners { round(corner, in: target, targetStride, over: canvas) }
        }
        CVBufferSetAttachment(result, kCVImageBufferColorPrimariesKey, kCVImageBufferColorPrimaries_ITU_R_709_2, .shouldPropagate)
        CVBufferSetAttachment(result, kCVImageBufferTransferFunctionKey, kCVImageBufferTransferFunction_sRGB, .shouldPropagate)
        CVBufferSetAttachment(result, kCVImageBufferAlphaChannelModeKey, kCVImageBufferAlphaChannelMode_PremultipliedAlpha, .shouldPropagate)
        return result
    }

    /// Lets the canvas through where the picture is cut off.
    private func round(_ corner: Corner, in target: UnsafeMutableRawPointer, _ stride: Int, over canvas: PixelImage) {
        for line in 0..<corner.side {
            let y = place.y + corner.y + line, x = place.x + corner.x
            let row = (target + y * stride + x * 4).assumingMemoryBound(to: UInt8.self)
            let behind = (canvas.data + y * canvas.stride + x * 4).assumingMemoryBound(to: UInt8.self)
            for column in 0..<corner.side {
                let opacity = Int(corner.opacity[line * corner.side + column])
                guard opacity < 255 else { continue }
                for channel in 0..<4 {
                    let index = column * 4 + channel, own = channel == 3 ? 255 : Int(row[index])
                    row[index] = UInt8((own * opacity + Int(behind[index]) * (255 - opacity) + 127) / 255)
                }
            }
        }
    }

    /// Has the core draw a white picture with the same corners, and keeps the opacity of those.
    private static func corners(radius: Double, look: Look, on white: Bitmap) throws -> [Corner] {
        // The curve of the system begins earlier than a circle would.
        let width = white.width, height = white.height, side = min(Int((radius * 1.6).rounded(.up)) + 2, width / 2, height / 2)
        guard radius > 0, side > 0 else { return [] }
        _ = white.write { bytes, stride in memset(bytes, 0xFF, stride * height) }
        guard let shaped = Bitmap(width: width, height: height, colorSpace: white.colorSpace) else { throw MovieError.failed }
        try white.read { image in
            try shaped.write { try PixelCore.render(image, look: look, into: $0, width: width, height: height, stride: $1) }
        }
        return shaped.read { image in
            [(0, 0), (width - side, 0), (0, height - side), (width - side, height - side)].map { x, y in
                var opacity: [UInt8] = []
                opacity.reserveCapacity(side * side)
                for line in 0..<side {
                    let row = (image.data + (y + line) * image.stride + x * 4).assumingMemoryBound(to: UInt8.self)
                    for column in 0..<side { opacity.append(row[column * 4 + 3]) }
                }
                return Corner(x: x, y: y, side: side, opacity: opacity)
            }
        }
    }

    private static func pixels(_ points: Double, _ scale: Double) -> Int { Int((max(points, 0) * scale).rounded()) }
}
