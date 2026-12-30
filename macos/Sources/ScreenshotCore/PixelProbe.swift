import CScreenshotCore

/// Looks at the pixels around a place, fast enough to follow the pointer.
public enum PixelProbe {
    /// The box of the line of text at a pixel, or nil if there is none. `scale` is the number of pixels per point.
    public static func textLine(in image: PixelImage, scale: Double, x: Int, y: Int) -> PixelRect? {
        var image = image.core, line = ScRect()
        guard sc_text_line_at(&image, scale, Int32(clamping: x), Int32(clamping: y), &line) else { return nil }
        return PixelRect(x: Int(line.x), y: Int(line.y), width: Int(line.width), height: Int(line.height))
    }

    /// How many pixels in each direction look like the one at `x`, `y`, without that one. `tolerance` is the largest
    /// difference in any channel. Nil outside of the image.
    public static func reach(
        in image: PixelImage, x: Int, y: Int, tolerance: UInt8
    ) -> (left: Int, up: Int, right: Int, down: Int)? {
        var image = image.core
        var reach = [Int32](repeating: 0, count: 4)
        guard sc_reach_at(&image, Int32(clamping: x), Int32(clamping: y), tolerance, &reach) else { return nil }
        return (left: Int(reach[0]), up: Int(reach[1]), right: Int(reach[2]), down: Int(reach[3]))
    }
}
