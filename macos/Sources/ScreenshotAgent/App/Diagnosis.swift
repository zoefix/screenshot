import AppKit
import ScreenshotCore
import ScreenshotKit

/// `Screenshot --diagnose` prints what a report about a problem needs: the system, the displays, and whether capturing
/// works and how fast it is. The only pixels it looks at are those of a small window of its own.
///
///     open -n -W --stdout report.txt /Applications/Screenshot.app --args --diagnose
///
/// Started from Terminal directly, the program would use Terminal's permission instead of its own.
final class Diagnosis {
    private static let argument = "--diagnose"
    private static let rounds = 20

    private let source = SystemScreenSource()
    private var hasProblem = false

    static func runIfAsked() {
        guard CommandLine.arguments.contains(argument) else { return }
        let app = NSApplication.shared
        app.setActivationPolicy(.accessory)
        Task {
            let diagnosis = Diagnosis()
            await diagnosis.report()
            exit(diagnosis.hasProblem ? 1 : 0)
        }
        app.run()
    }

    private func report() async {
        print("Screenshot \(AppIdentity.version), macOS \(ProcessInfo.processInfo.operatingSystemVersionString)")
        await checkFormats()
        guard ScreenPermission.isGranted else { return problem("Screen recording is not allowed.") }
        print("Screen recording is allowed.")
        for screen in NSScreen.screens {
            let display = screen.display, pixels = CGSize(width: display.frame.width * display.scale, height: display.frame.height * display.scale)
            print("Display \(display.id): \(Int(pixels.width)) × \(Int(pixels.height)) pixels, \(display.scale)×, \(screen.colorSpace?.localizedName ?? "unknown colors")")
            await check(screen)
        }
        await checkWindow()
        await measure()
    }

    /// Shows four colors for a moment and looks for them in a picture of the display.
    private func check(_ screen: NSScreen) async {
        let colors: [UInt32] = [0xFF0000, 0x00C040, 0x2060FF, 0xF0F0F0], tile = CGSize(width: 40, height: 30), display = screen.display
        let place = CGRect(x: screen.visibleFrame.minX + 20, y: screen.visibleFrame.maxY - 80, width: tile.width * 4, height: tile.height)
        let window = NSWindow(contentRect: place, styleMask: .borderless, backing: .buffered, defer: false)
        window.level = .screenSaver
        window.ignoresMouseEvents = true
        window.isReleasedWhenClosed = false
        window.contentView = NSImageView(image: NSImage(size: place.size, flipped: false) { _ in
            for (index, color) in colors.enumerated() {
                NSColor(srgbRed: CGFloat(color >> 16) / 255, green: CGFloat(color >> 8 & 0xFF) / 255, blue: CGFloat(color & 0xFF) / 255, alpha: 1).setFill()
                CGRect(x: CGFloat(index) * tile.width, y: 0, width: tile.width, height: tile.height).fill()
            }
            return true
        })
        window.orderFrontRegardless()
        defer { window.close() }
        let places = colors.indices.map { Desktop.flipped(CGPoint(x: place.minX + (CGFloat($0) + 0.5) * tile.width, y: place.midY)) }
        do {
            var worst = 255
            // The window needs a moment to appear, and something else may be in front of it for another one.
            for _ in 0..<12 where worst > 4 {
                try await Task.sleep(for: .milliseconds(150))
                guard let frame = try await source.capture([display], options: CaptureOptions(includesOwnWindows: true)).first else {
                    return problem("There is no picture of this display.")
                }
                let expected = Int((display.frame.width * display.scale).rounded())
                guard frame.picture.width == expected else { return problem("The picture is \(frame.picture.width) pixels wide, not \(expected).") }
                worst = zip(colors, places).map { color, place in
                    let pixel = display.pixel(at: place)
                    guard let seen = frame.picture.color(x: pixel.x, y: pixel.y) else { return 255 }
                    let wanted = [color >> 16, color >> 8 & 0xFF, color & 0xFF].map(Int.init)
                    return zip(wanted, [seen.red, seen.green, seen.blue]).map { abs($0 - Int($1)) }.max() ?? 255
                }.max() ?? 255
            }
            if worst <= 4 { print("  Test colors: in place, off by \(worst) of 255 at most.") } else { problem("The test colors are off by \(worst) of 255.") }
        } catch {
            problem("Capturing failed: \(error)")
        }
    }

    /// Writes a picture in every format the encoder service offers and reads it again.
    private func checkFormats() async {
        let width = 640, height = 400
        guard let picture = Bitmap(width: width, height: height, colorSpace: CGColorSpace(name: CGColorSpace.displayP3)!) else {
            return problem("There is no memory for a picture.")
        }
        picture.write { bytes, stride in
            for y in 0..<height {
                for x in 0..<width {
                    bytes.storeBytes(of: 0xFF00_0000 | UInt32(x * 255 / width) << 16 | UInt32(y * 255 / height) << 8, toByteOffset: y * stride + x * 4, as: UInt32.self)
                }
            }
        }
        var sizes: [String] = []
        for format in ImageFormat.allCases where format != .png {
            let job = EncodeJob(format: format, quality: 0.8, pixelsPerPoint: 2, colorProfile: picture.colorSpace.copyICCData() as Data?)
            do {
                let data = try await EncoderClient().encode(picture, job: job)
                if format != .pdf {
                    guard let source = CGImageSourceCreateWithData(data as CFData, nil), let image = CGImageSourceCreateImageAtIndex(source, 0, nil),
                          image.width == width, image.height == height else {
                        problem("The \(format.rawValue) file cannot be read.")
                        continue
                    }
                }
                sizes.append("\(format.rawValue) \(data.count / 1024) KB")
            } catch {
                problem("Writing \(format.rawValue) failed: \(error)")
            }
        }
        if !sizes.isEmpty { print("Formats: \(sizes.joined(separator: ", ")).") }
    }

    /// Captures a window on its own, which has to come without its corners.
    private func checkWindow() async {
        guard let area = NSScreen.main?.visibleFrame else { return }
        let window = NSWindow(
            contentRect: CGRect(x: area.maxX - 260, y: area.maxY - 180, width: 240, height: 120), styleMask: .titled, backing: .buffered, defer: false)
        window.title = "Screenshot"
        window.level = .floating
        window.ignoresMouseEvents = true
        window.isReleasedWhenClosed = false
        window.orderFrontRegardless()
        defer { window.close() }
        do {
            try await Task.sleep(for: .milliseconds(400))
            let picture = try await source.capture(window: CGWindowID(window.windowNumber), options: CaptureOptions()).picture
            let corner = opacity(of: picture, x: 0, y: 0), center = opacity(of: picture, x: picture.width / 2, y: picture.height / 2)
            if corner == 0, center == 255 {
                print("Window: \(picture.width) × \(picture.height) pixels with transparent corners.")
            } else {
                problem("The window has an opacity of \(corner) in its corner and \(center) in its center.")
            }
        } catch {
            problem("Capturing a window failed: \(error)")
        }
    }

    private func opacity(of picture: Bitmap, x: Int, y: Int) -> UInt8 {
        picture.read(PixelRect(x: x, y: y, width: 1, height: 1)) { $0.data.load(fromByteOffset: 3, as: UInt8.self) }
    }

    /// From the shortcut until an area can be selected, with an overlay that nobody sees.
    private func measure() async {
        let suite = "io.github.zoefix.screenshot.diagnosis"
        defer { UserDefaults.standard.removePersistentDomain(forName: suite) }
        let preferences = Preferences(suite: suite), system = CaptureEnvironment.system
        let environment = CaptureEnvironment(screens: system.screens, pointer: system.pointer) { panel, _ in
            panel.alphaValue = 0
            panel.ignoresMouseEvents = true
            panel.orderFrontRegardless()
        }
        let delivery = ImageDelivery(preferences: preferences, encoder: EncoderClient(), thumbnails: ThumbnailStack(preferences: preferences))
        let captures = CaptureController(source: source, preferences: preferences, delivery: delivery, environment: environment)
        var times: [Double] = [], completeTimes: [Double] = []
        for round in 0...Self.rounds {
            let start = ContinuousClock.now
            captures.start(.area)
            while captures.currentSession == nil {
                guard ContinuousClock.now - start < .seconds(5) else { return problem("The selection did not open within 5 seconds.") }
                try? await Task.sleep(for: .milliseconds(1))
            }
            CATransaction.flush()
            let time = (ContinuousClock.now - start) / .milliseconds(1)
            while captures.currentSession?.isComplete == false, ContinuousClock.now - start < .seconds(5) { try? await Task.sleep(for: .milliseconds(1)) }
            CATransaction.flush()
            // The first one loads what stays loaded in the resident app.
            if round > 0 {
                times.append(time)
                completeTimes.append((ContinuousClock.now - start) / .milliseconds(1))
            }
            captures.currentSession?.cancel()
            try? await Task.sleep(for: .milliseconds(120))
        }
        for (name, times) in [("Shortcut to selection", times.sorted()), ("The same for all displays", completeTimes.sorted())] {
            print(String(format: "%@: median %.0f ms, slowest %.0f ms.", name, times[times.count / 2], times[times.count - 1]))
        }
    }

    private func problem(_ text: String) {
        hasProblem = true
        print("PROBLEM: \(text)")
    }
}
