import CoreMedia
import ScreenCaptureKit
import ScreenshotKit

/// The real screen, through ScreenCaptureKit.
nonisolated struct SystemScreenSource: ScreenSource {
    func capture(_ displays: [Display], options: CaptureOptions) async throws -> [Frame] {
        let content = try await shareableContent()
        let own = options.includesOwnWindows ? [] : content.applications.filter { $0.processID == getpid() }
        let hidden = options.includesDesktopIcons ? [] : content.windows.filter(Self.isDesktopIcons)

        return try await withThrowingTaskGroup(of: (Int, Frame).self) { group in
            for (index, display) in displays.enumerated() {
                guard let source = content.displays.first(where: { $0.displayID == display.id }) else { continue }
                // The two initializers cannot be combined: leaving out windows is only possible one by one.
                let filter = hidden.isEmpty
                    ? SCContentFilter(display: source, excludingApplications: own, exceptingWindows: [])
                    : SCContentFilter(display: source, excludingWindows: hidden + content.windows.filter { window in
                        own.contains { $0.processID == window.owningApplication?.processID }
                    })
                filter.includeMenuBar = true
                // Only its own task touches it from here on.
                nonisolated(unsafe) let view = filter
                group.addTask {
                    let configuration = Self.configuration(options)
                    configuration.width = Int((display.frame.width * display.scale).rounded())
                    configuration.height = Int((display.frame.height * display.scale).rounded())
                    let picture = try await Self.picture(view, configuration, colorSpace: CGDisplayCopyColorSpace(display.id))
                    return (index, Frame(display: display, picture: picture))
                }
            }
            var frames: [(Int, Frame)] = []
            for try await frame in group { frames.append(frame) }
            guard !frames.isEmpty else { throw CaptureError.failed("no display") }
            return frames.sorted { $0.0 < $1.0 }.map(\.1)
        }
    }

    func capture(window id: CGWindowID, options: CaptureOptions) async throws -> WindowShot {
        let content = try await shareableContent()
        guard let window = content.windows.first(where: { $0.windowID == id }) else { throw CaptureError.windowGone }
        let filter = SCContentFilter(desktopIndependentWindow: window)
        let scale = CGFloat(filter.pointPixelScale)
        let configuration = Self.configuration(options)
        configuration.width = Int((filter.contentRect.width * scale).rounded())
        configuration.height = Int((filter.contentRect.height * scale).rounded())
        configuration.ignoreShadowsSingleWindow = true
        configuration.ignoreGlobalClipSingleWindow = true
        let center = CGPoint(x: window.frame.midX, y: window.frame.midY)
        var display = CGMainDisplayID(), count: UInt32 = 0
        CGGetDisplaysWithPoint(center, 1, &display, &count)
        let picture = try await Self.picture(filter, configuration, colorSpace: CGDisplayCopyColorSpace(display))
        return WindowShot(picture: picture, scale: scale)
    }

    func windows() -> [WindowInfo] {
        guard let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[CFString: Any]]
        else { return [] }
        return list.compactMap { entry in
            guard let layer = entry[kCGWindowLayer] as? Int, layer == 0 || layer == Int(CGWindowLevelForKey(.modalPanelWindow)),
                  let alpha = entry[kCGWindowAlpha] as? Double, alpha > 0.05,
                  let process = entry[kCGWindowOwnerPID] as? pid_t, process != getpid(),
                  let id = entry[kCGWindowNumber] as? CGWindowID,
                  let bounds = entry[kCGWindowBounds] as? NSDictionary, let frame = CGRect(dictionaryRepresentation: bounds),
                  frame.width >= 40, frame.height >= 40
            else { return nil }
            return WindowInfo(id: id, frame: frame, appName: entry[kCGWindowOwnerName] as? String, processID: process)
        }
    }

    private func shareableContent() async throws -> SCShareableContent {
        do {
            return try await SCShareableContent.excludingDesktopWindows(false, onScreenWindowsOnly: true)
        } catch let error as SCStreamError where error.code == .userDeclined {
            throw CaptureError.noPermission
        } catch {
            throw CaptureError.failed(error.localizedDescription)
        }
    }

    private static func configuration(_ options: CaptureOptions) -> SCStreamConfiguration {
        let configuration = SCStreamConfiguration()
        configuration.pixelFormat = kCVPixelFormatType_32BGRA
        configuration.captureResolution = .best
        configuration.showsCursor = options.includesPointer
        configuration.scalesToFit = false
        return configuration
    }

    private static func picture(
        _ filter: SCContentFilter, _ configuration: SCStreamConfiguration, colorSpace: CGColorSpace
    ) async throws -> Picture {
        let buffer: CMSampleBuffer
        do {
            buffer = try await SCScreenshotManager.captureSampleBuffer(contentFilter: filter, configuration: configuration)
        } catch let error as SCStreamError where error.code == .userDeclined {
            throw CaptureError.noPermission
        } catch {
            throw CaptureError.failed(error.localizedDescription)
        }
        guard let pixels = buffer.imageBuffer, let surface = CVPixelBufferGetIOSurface(pixels)?.takeUnretainedValue() else {
            throw CaptureError.failed("no surface")
        }
        // Toll-free bridging needs the detour through AnyObject.
        return Picture(surface: unsafeDowncast(surface as AnyObject, to: IOSurface.self), colorSpace: colorSpace)
    }

    private static func isDesktopIcons(_ window: SCWindow) -> Bool {
        window.owningApplication?.bundleIdentifier == "com.apple.finder"
            && window.windowLayer == Int(CGWindowLevelForKey(.desktopIconWindow))
    }
}
