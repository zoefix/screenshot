import AppKit
import CoreMedia
import os
import ScreenCaptureKit
import ScreenshotKit

/// The real screen, through ScreenCaptureKit.
nonisolated final class SystemScreenSource: ScreenSource {
    private static let modalPanels = Int(CGWindowLevelForKey(.modalPanelWindow))

    /// What it takes to capture a display. Asking the system for it lasts about as long as taking the picture, and the
    /// answer is nearly always the same as before.
    private struct Known {
        var displays: [SCDisplay] = []
        var own: [SCRunningApplication] = []
    }

    private let known = OSAllocatedUnfairLock(uncheckedState: Known())

    /// Asks in advance, so that the first capture is as fast as all others.
    func prepare() async { _ = try? await look(for: Self.ownProcesses()) }

    func capture(_ displays: [Display], options: CaptureOptions) async throws -> [Frame] {
        let own = options.includesOwnWindows ? [] : Self.ownProcesses()
        if options.includesDesktopIcons, let known = recall(displays, own) {
            do {
                return try await pictures(of: displays, known, without: [], options)
            } catch CaptureError.noPermission {
                throw CaptureError.noPermission
            } catch {
                // Something has changed without anybody noticing. The question has to be asked again.
                Log.capture.notice("Capturing again: \(String(describing: error), privacy: .public)")
            }
        }
        let (fresh, windows) = try await look(for: own)
        // Windows can only be left out one by one or by app, so those of this app join the icons.
        let hidden = options.includesDesktopIcons ? [] : windows.filter { window in
            Self.isDesktopIcons(window) || own.contains(window.owningApplication?.processID ?? 0)
        }
        return try await pictures(of: displays, fresh, without: hidden, options)
    }

    private func recall(_ displays: [Display], _ own: Set<pid_t>) -> Known? {
        let known = known.withLockUnchecked { $0 }
        let hasDisplays = displays.allSatisfy { display in
            known.displays.contains { $0.displayID == display.id && $0.frame == display.frame }
        }
        guard hasDisplays, own.isSubset(of: known.own.map(\.processID)) else { return nil }
        return Known(displays: known.displays, own: known.own.filter { own.contains($0.processID) })
    }

    private func look(for own: Set<pid_t>) async throws -> (Known, [SCWindow]) {
        let content = try await shareableContent(), found = content.applications.filter { own.contains($0.processID) }
        known.withLockUnchecked { known in
            known.displays = content.displays
            // Those without a window at the moment will be needed again.
            known.own = found + known.own.filter { !own.contains($0.processID) && kill($0.processID, 0) == 0 }
        }
        return (Known(displays: content.displays, own: found), content.windows)
    }

    private func pictures(of displays: [Display], _ known: Known, without hidden: [SCWindow], _ options: CaptureOptions) async throws -> [Frame] {
        try await withThrowingTaskGroup(of: (Int, Frame).self) { group in
            for (index, display) in displays.enumerated() {
                guard let source = known.displays.first(where: { $0.displayID == display.id }) else { continue }
                let filter = hidden.isEmpty
                    ? SCContentFilter(display: source, excludingApplications: known.own, exceptingWindows: [])
                    : SCContentFilter(display: source, excludingWindows: hidden)
                filter.includeMenuBar = true
                // Only its own task touches it from here on.
                nonisolated(unsafe) let view = filter
                group.addTask {
                    let configuration = Self.configuration(options)
                    let width = Int((display.frame.width * display.scale).rounded()), height = Int((display.frame.height * display.scale).rounded())
                    configuration.width = width
                    configuration.height = height
                    async let light = options.keepsLight && display.showsLight ? Self.light(view, width: width, height: height, options) : nil
                    let picture = try await Self.picture(view, configuration, colorSpace: CGDisplayCopyColorSpace(display.id))
                    return (index, Frame(display: display, picture: picture, light: await light))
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
        guard options.keepsLight else { return WindowShot(picture: picture, scale: scale) }
        let light = await Self.light(filter, width: configuration.width, height: configuration.height, options, isAlone: true)
        return WindowShot(picture: picture, scale: scale, light: light)
    }

    private static func onScreen() -> [[CFString: Any]] {
        CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[CFString: Any]] ?? []
    }

    /// The processes of this app that show something: thumbnails here, settings in Studio.
    private static func ownProcesses() -> Set<pid_t> {
        let studio = NSRunningApplication.runningApplications(withBundleIdentifier: AppIdentity.studioBundleID).map(\.processIdentifier)
        let own = Set(studio + [getpid()])
        return Set(onScreen().compactMap { $0[kCGWindowOwnerPID] as? pid_t }.filter(own.contains))
    }

    func windows() -> [WindowInfo] { Self.windows(in: Self.onScreen()) }
    func overlays() -> [WindowInfo] { Self.overlays(in: Self.onScreen()) }

    /// `entries` are what the system says about everything on the screen.
    static func windows(in entries: [[CFString: Any]]) -> [WindowInfo] {
        visible(entries, atLeast: 40) { $0 == 0 || $0 == modalPanels }
    }

    /// Whatever is smaller belongs to the menu bar.
    static func overlays(in entries: [[CFString: Any]]) -> [WindowInfo] {
        visible(entries, atLeast: 60) { $0 > 0 && $0 != modalPanels }
    }

    private static func visible(_ entries: [[CFString: Any]], atLeast side: CGFloat, on isWanted: (_ layer: Int) -> Bool) -> [WindowInfo] {
        entries.compactMap { entry in
            guard let layer = entry[kCGWindowLayer] as? Int, isWanted(layer),
                  let alpha = entry[kCGWindowAlpha] as? Double, alpha > 0.05,
                  let process = entry[kCGWindowOwnerPID] as? pid_t, process != getpid(),
                  let id = entry[kCGWindowNumber] as? CGWindowID,
                  let bounds = entry[kCGWindowBounds] as? NSDictionary, let frame = CGRect(dictionaryRepresentation: bounds),
                  frame.width >= side, frame.height >= side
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
    ) async throws -> Bitmap {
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
        return Bitmap(surface: unsafeDowncast(surface as AnyObject, to: IOSurface.self), colorSpace: colorSpace)
    }

    /// The same picture with everything that is brighter than white. Whatever goes wrong with it, there is still the other one.
    private static func light(_ filter: SCContentFilter, width: Int, height: Int, _ options: CaptureOptions, isAlone: Bool = false) async -> CGImage? {
        let configuration = SCScreenshotConfiguration()
        configuration.width = width
        configuration.height = height
        configuration.showsCursor = options.includesPointer
        configuration.ignoreShadows = isAlone
        configuration.ignoreClipping = isAlone
        configuration.displayIntent = .local
        // macOS 27 cuts off everything above white if it is asked for the bright picture alone, and hands it over as the other one if it is asked
        // for both.
        configuration.dynamicRange = .bothSDRAndHDR
        do {
            let output = try await SCScreenshotManager.captureScreenshot(contentFilter: filter, configuration: configuration)
            return [output.hdrImage, output.sdrImage].compactMap(\.self).first {
                $0.bitmapInfo.contains(.floatComponents) && $0.width == width && $0.height == height
            }
        } catch {
            Log.capture.notice("No bright picture: \(String(describing: error), privacy: .public)")
            return nil
        }
    }

    private static func isDesktopIcons(_ window: SCWindow) -> Bool {
        window.owningApplication?.bundleIdentifier == "com.apple.finder"
            && window.windowLayer == Int(CGWindowLevelForKey(.desktopIconWindow))
    }
}
