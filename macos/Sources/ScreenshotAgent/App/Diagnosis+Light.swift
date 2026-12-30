import AppKit
import Export
import ImageIO
import ScreenshotCore
import ScreenshotKit

/// Shows a patch that is twice as bright as white on a display that can do that, and looks for it in the file that a capture of it becomes.
extension Diagnosis {
    private static let brightness = 2.0

    func checkLight() async {
        guard Machine.capturesLight, let screen = NSScreen.screens.first(where: { $0.display.showsLight }) else {
            return print("HDR: skipped, because no display can show it.")
        }
        guard let patch = Self.patch() else { return problem("HDR: there is no patch.") }
        let size = CGSize(width: 160, height: 100), display = screen.display
        let place = CGRect(x: screen.visibleFrame.minX + 20, y: screen.visibleFrame.maxY - size.height - 20, width: size.width, height: size.height)
        let window = NSWindow(contentRect: place, styleMask: .borderless, backing: .buffered, defer: false)
        window.level = .screenSaver
        window.ignoresMouseEvents = true
        window.isReleasedWhenClosed = false
        let view = NSImageView(image: NSImage(cgImage: patch, size: size))
        view.preferredImageDynamicRange = .high
        window.contentView = view
        window.orderFrontRegardless()
        defer { window.close() }
        do {
            // The display needs a moment to get brighter.
            try await Task.sleep(for: .seconds(1))
            let frames = try await SystemScreenSource().capture([display], options: CaptureOptions(includesOwnWindows: true, keepsLight: true))
            let area = Desktop.flipped(place.insetBy(dx: 20, dy: 20)), loader = ContentLoader(source: SystemScreenSource(), options: CaptureOptions())
            let content = try loader.content(of: area, in: frames, withLight: true)
            guard content.light != nil else { return problem("HDR: the capture is no brighter than white.") }
            let suite = "io.github.zoefix.screenshot.diagnosis", preferences = Preferences(suite: suite)
            defer { UserDefaults.standard.removePersistentDomain(forName: suite) }
            preferences[Key.imageFormat] = .heic
            let exporter = ImageExporter(settings: ExportSettings(preferences, style: .plain), encoder: EncoderClient())
            let file = try await exporter.file(exporter.prepare(content)), found = Self.brightness(of: file)
            if let found, abs(found - Self.brightness) < 0.3 {
                print(String(format: "HDR: what is %.1f times as bright as white is so in the file as well (%.2f).", Self.brightness, found))
            } else {
                problem("HDR: the file has \(found.map { String(format: "%.2f", $0) } ?? "nothing") instead of \(Self.brightness).")
            }
        } catch {
            problem("HDR: \(error)")
        }
    }

    private static let info = CGImageAlphaInfo.premultipliedLast.rawValue | CGBitmapInfo.floatComponents.rawValue

    private static func patch() -> CGImage? {
        guard let space = CGColorSpace(name: CGColorSpace.extendedLinearSRGB),
              let color = CGColor(colorSpace: space, components: [brightness, brightness, brightness, 1]),
              let context = CGContext(
                data: nil, width: 16, height: 10, bitsPerComponent: 16, bytesPerRow: 0, space: space,
                bitmapInfo: info | CGBitmapInfo.byteOrder16Little.rawValue) else { return nil }
        context.setFillColor(color)
        context.fill(CGRect(x: 0, y: 0, width: 16, height: 10))
        return context.makeImage()
    }

    /// Of the middle of an image, as a screen for HDR shows it. 1 is white.
    private static func brightness(of file: Data) -> Double? {
        guard let source = CGImageSourceCreateWithData(file as CFData, nil), let space = CGColorSpace(name: CGColorSpace.extendedLinearSRGB),
              let image = CGImageSourceCreateImageAtIndex(source, 0, [kCGImageSourceDecodeRequest: kCGImageSourceDecodeToHDR] as CFDictionary),
              let context = CGContext(
                data: nil, width: 1, height: 1, bitsPerComponent: 32, bytesPerRow: 16, space: space,
                bitmapInfo: info | CGBitmapInfo.byteOrder32Little.rawValue) else { return nil }
        context.draw(image, in: CGRect(x: -image.width / 2, y: -image.height / 2, width: image.width, height: image.height))
        return context.data.map { Double($0.load(fromByteOffset: 4, as: Float.self)) }
    }
}
