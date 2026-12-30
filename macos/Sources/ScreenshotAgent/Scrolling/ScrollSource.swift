import CoreMedia
import os
import ScreenCaptureKit
import ScreenshotKit

/// Pictures of an area for as long as it changes.
nonisolated protocol ScrollSource: Sendable {
    /// `area` is in desktop points. The stream ends when nobody listens any more.
    func pictures(of area: CGRect, on display: Display, colorSpace: CGColorSpace) -> AsyncThrowingStream<Bitmap, any Error>
}

/// The real screen, without anything that belongs to this app.
nonisolated struct SystemScrollSource: ScrollSource {
    /// Only for a page that is one of them.
    var showsOwnWindows = false

    func pictures(of area: CGRect, on display: Display, colorSpace: CGColorSpace) -> AsyncThrowingStream<Bitmap, any Error> {
        // Only the latest picture counts: an older one that was not needed in time would only hold up the next.
        AsyncThrowingStream(bufferingPolicy: .bufferingNewest(1)) { continuation in
            let receiver = Receiver(continuation, colorSpace: colorSpace, showsOwnWindows: showsOwnWindows)
            let work = Task {
                do {
                    let stream = try await receiver.stream(area, display)
                    try await stream.startCapture()
                } catch let error as SCStreamError where error.code == .userDeclined {
                    continuation.finish(throwing: CaptureError.noPermission)
                } catch {
                    continuation.finish(throwing: CaptureError.failed(error.localizedDescription))
                }
            }
            continuation.onTermination = { _ in
                work.cancel()
                receiver.stop()
            }
        }
    }
}

private nonisolated final class Receiver: NSObject, SCStreamOutput, SCStreamDelegate, Sendable {
    private struct State {
        var stream: SCStream?
        var isStopped = false
    }

    private let continuation: AsyncThrowingStream<Bitmap, any Error>.Continuation
    private let colorSpace: CGColorSpace
    private let showsOwnWindows: Bool
    private let queue = DispatchQueue(label: "io.github.zoefix.screenshot.scrolling", qos: .userInteractive)
    /// The stream is only ever started and stopped, both of which any thread may do.
    private let state = OSAllocatedUnfairLock(uncheckedState: State())

    init(_ continuation: AsyncThrowingStream<Bitmap, any Error>.Continuation, colorSpace: CGColorSpace, showsOwnWindows: Bool) {
        self.continuation = continuation
        self.colorSpace = colorSpace
        self.showsOwnWindows = showsOwnWindows
    }

    func stream(_ area: CGRect, _ display: Display) async throws -> SCStream {
        let content = try await SCShareableContent.excludingDesktopWindows(false, onScreenWindowsOnly: true)
        guard let source = content.displays.first(where: { $0.displayID == display.id }) else { throw CaptureError.failed("no display") }
        let own = showsOwnWindows ? [] : content.applications.filter { $0.processID == getpid() }
        let configuration = SCStreamConfiguration()
        configuration.pixelFormat = kCVPixelFormatType_32BGRA
        configuration.sourceRect = area.offsetBy(dx: -display.frame.minX, dy: -display.frame.minY)
        configuration.width = Int((area.width * display.scale).rounded())
        configuration.height = Int((area.height * display.scale).rounded())
        configuration.minimumFrameInterval = CMTime(value: 1, timescale: 20)
        configuration.queueDepth = 4
        configuration.showsCursor = false
        configuration.captureResolution = .best
        // Every picture of the display has the same colors as long as nobody asks for others.
        if let name = colorSpace.name { configuration.colorSpaceName = name }
        let stream = SCStream(
            filter: SCContentFilter(display: source, excludingApplications: own, exceptingWindows: []), configuration: configuration, delegate: self)
        try stream.addStreamOutput(self, type: .screen, sampleHandlerQueue: queue)
        let isStopped = state.withLockUnchecked {
            $0.stream = stream
            return $0.isStopped
        }
        guard !isStopped else { throw CancellationError() }
        return stream
    }

    func stop() {
        let stream = state.withLockUnchecked { state in
            defer { state.stream = nil }
            state.isStopped = true
            return state.stream
        }
        stream?.stopCapture { _ in }
    }

    func stream(_ stream: SCStream, didOutputSampleBuffer buffer: CMSampleBuffer, of type: SCStreamOutputType) {
        guard type == .screen, isComplete(buffer), let pixels = buffer.imageBuffer,
              let surface = CVPixelBufferGetIOSurface(pixels)?.takeUnretainedValue() else { return }
        let picture = Bitmap(surface: unsafeDowncast(surface as AnyObject, to: IOSurface.self), colorSpace: colorSpace)
        // The system writes the next picture into the same memory as soon as the buffer is gone, so this is a copy.
        guard let copy = picture.copy() else { return }
        continuation.yield(copy)
    }

    func stream(_ stream: SCStream, didStopWithError error: any Error) {
        continuation.finish(throwing: CaptureError.failed(error.localizedDescription))
    }

    private func isComplete(_ buffer: CMSampleBuffer) -> Bool {
        let attachments = CMSampleBufferGetSampleAttachmentsArray(buffer, createIfNecessary: false) as? [[SCStreamFrameInfo: Any]]
        return (attachments?.first?[.status] as? Int).flatMap(SCFrameStatus.init) == .complete
    }
}
