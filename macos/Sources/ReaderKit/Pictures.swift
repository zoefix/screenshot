import CoreGraphics
import CoreVideo

/// What Vision gets to see of a region: one picture at a time, because each of them takes up as much as 15 MB.
struct Pictures: Sendable {
    /// Of the region, in pixels.
    let size: CGSize
    let tiles: [[Tile]]
    private let painter: Painter
    private let progress: @Sendable () -> Void

    /// `progress` is called before each picture.
    init(of job: CheckedJob, progress: @escaping @Sendable () -> Void) {
        size = CGSize(width: job.region.width, height: job.region.height)
        tiles = Tiling.tiles(for: size, scale: job.scale)
        painter = Painter(job: job)
        self.progress = progress
    }

    /// Goes no further when nobody waits for the result anymore.
    func picture(of tile: Tile) throws -> CVPixelBuffer {
        try Task.checkCancellation()
        progress()
        return try painter.picture(of: tile)
    }
}
