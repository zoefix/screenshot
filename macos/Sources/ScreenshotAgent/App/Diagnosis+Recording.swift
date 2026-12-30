import AppKit
import ImageIO
import ScreenshotKit

/// Records a small window of its own that changes its color, and turns the movie into an animation.
extension Diagnosis {
    private static let colors: [NSColor] = [.init(srgbRed: 1, green: 0, blue: 0, alpha: 1), .init(srgbRed: 0, green: 0.75, blue: 0.25, alpha: 1), .init(srgbRed: 0.1, green: 0.3, blue: 1, alpha: 1)]

    func checkRecording() async {
        guard let screen = NSScreen.main else { return }
        let size = CGSize(width: 240, height: 160), display = screen.display
        let place = CGRect(x: screen.visibleFrame.minX + 20, y: screen.visibleFrame.maxY - size.height - 20, width: size.width, height: size.height)
        let window = NSWindow(contentRect: place, styleMask: .borderless, backing: .buffered, defer: false)
        window.level = .screenSaver
        window.ignoresMouseEvents = true
        window.isReleasedWhenClosed = false
        window.backgroundColor = Self.colors[0]
        window.orderFrontRegardless()
        let folder = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString, directoryHint: .isDirectory)
        defer {
            window.close()
            try? FileManager.default.removeItem(at: folder)
        }
        do {
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            let bookmark = try folder.bookmarkData(), area = Desktop.flipped(place).offsetBy(dx: -display.frame.minX, dy: -display.frame.minY)
            let job = RecordJob(
                source: .display(display.id), area: area, width: Int(size.width * display.scale), height: Int(size.height * display.scale),
                framesPerSecond: 30, capturesSystemSound: true, folder: bookmark)
            try await Task.sleep(for: .milliseconds(300))
            let client = RecorderClient(), start = ContinuousClock.now
            try await client.start(job)
            let beginning = (ContinuousClock.now - start) / .milliseconds(1)
            for color in Self.colors {
                window.backgroundColor = color
                try await Task.sleep(for: .milliseconds(600))
            }
            let result = try await client.stop().result
            guard (1.2...2.6).contains(result.seconds), result.sounds == [.system] else {
                return problem("The recording has \(result.seconds) seconds and \(result.sounds.count) sounds.")
            }
            try await MovieConverter().convert(result.file, in: bookmark, MovieJob(format: .gif, framesPerSecond: 15), to: "copy.gif")
            try await MovieConverter().convert(result.file, in: bookmark, MovieJob(start: 0.5, speed: 2), to: "copy.mp4")
            let (pictures, colors) = try Self.look(at: folder.appending(path: "copy.gif"))
            let bytes = try ["copy.gif", "copy.mp4"].map { try folder.appending(path: $0).resourceValues(forKeys: [.fileSizeKey]).fileSize ?? 0 }
            guard colors == [0, 1, 2] else { return problem("The recording shows the colors \(colors), in \(pictures) pictures.") }
            print(String(
                format: "Recording: began after %.0f ms, %.1f seconds, %d × %d pixels, %lld KB. As GIF %d KB with %d pictures, cut and faster %d KB.",
                beginning, result.seconds, result.width, result.height, result.bytes / 1024, bytes[0] / 1024, pictures, bytes[1] / 1024))
        } catch {
            problem("Recording failed: \(error)")
        }
    }

    /// How many pictures an animation has, and which of the colors it goes through.
    private static func look(at file: URL) throws -> (pictures: Int, colors: [Int]) {
        guard let source = CGImageSourceCreateWithURL(file as CFURL, nil) else { return (0, []) }
        let count = CGImageSourceGetCount(source)
        var seen: [Int] = []
        for index in 0..<count {
            guard let image = CGImageSourceCreateImageAtIndex(source, index, nil), let sRGB = CGColorSpace(name: CGColorSpace.sRGB) else { continue }
            var pixel = [UInt8](repeating: 0, count: 4)
            let context = CGContext(
                data: &pixel, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4, space: sRGB, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
            context?.draw(image, in: CGRect(x: -image.width / 2, y: -image.height / 2, width: image.width, height: image.height))
            let distances = colors.map { color in
                zip([color.redComponent, color.greenComponent, color.blueComponent], pixel).map { abs($0 * 255 - CGFloat($1)) }.max() ?? 255
            }
            if let best = distances.indices.min(by: { distances[$0] < distances[$1] }), distances[best] < 40, seen.last != best { seen.append(best) }
        }
        return (count, seen)
    }
}
