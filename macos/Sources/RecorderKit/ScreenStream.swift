import CoreMedia
import ScreenCaptureKit
import ScreenshotKit

enum RecordError: Error, Equatable {
    case badInput
    /// The display or the window is not there any more.
    case sourceGone
    case noPermission
    case diskFull
    /// It was over before the first picture.
    case empty
}

/// What arrives while the screen is recorded.
enum StreamEvent {
    case picture(CMSampleBuffer)
    case sound(CMSampleBuffer, RecordResult.Sound)
    case end(RecordEnding)
}

/// Where the pictures and sounds of a recording come from. Tests make their own.
protocol RecordSource: Sendable {
    /// Calls `receive` on the queue until it is stopped. Nothing else may be asked for before this has returned.
    func start(_ job: RecordJob, on queue: DispatchQueue, _ receive: @escaping @Sendable (StreamEvent) -> Void) async throws
    /// These windows of the app belong into the picture from now on, and no others.
    func show(windows: [UInt32]) async throws
    func stop() async
}

/// The real screen, through ScreenCaptureKit.
final class ScreenStream: RecordSource, @unchecked Sendable {
    /// Buffers for pictures. Fewer let pictures get lost, each one takes up 21 MB for a display of 5120 × 2880.
    private static let buffers = 4

    /// Set once, before anybody else can ask for them.
    private var stream: SCStream?
    private var receiver: Receiver?
    private var job: RecordJob?

    func start(_ job: RecordJob, on queue: DispatchQueue, _ receive: @escaping @Sendable (StreamEvent) -> Void) async throws {
        do {
            let receiver = Receiver(queue, receive)
            let stream = SCStream(filter: try await Self.filter(job), configuration: Self.configuration(job), delegate: receiver)
            try stream.addStreamOutput(receiver, type: .screen, sampleHandlerQueue: queue)
            if job.capturesSystemSound { try stream.addStreamOutput(receiver, type: .audio, sampleHandlerQueue: queue) }
            if job.microphone != nil { try stream.addStreamOutput(receiver, type: .microphone, sampleHandlerQueue: queue) }
            (self.stream, self.receiver, self.job) = (stream, receiver, job)
            try await stream.startCapture()
        } catch let error as SCStreamError where error.code == .userDeclined {
            throw RecordError.noPermission
        }
    }

    func show(windows: [UInt32]) async throws {
        guard let stream, var job, case .display = job.source else { return }
        job.shownWindows = windows
        try await stream.updateContentFilter(try await Self.filter(job))
    }

    /// Fails when it has ended by itself already, which is just as well.
    func stop() async { try? await stream?.stopCapture() }

    private static func filter(_ job: RecordJob) async throws -> SCContentFilter {
        let content = try await SCShareableContent.excludingDesktopWindows(false, onScreenWindowsOnly: false)
        switch job.source {
        case .window(let id):
            guard let window = content.windows.first(where: { $0.windowID == id }) else { throw RecordError.sourceGone }
            // This filter asks the window server, and the system aborts a process without an interface that has never done so
            // before. Asking for a display is enough.
            _ = CGMainDisplayID()
            return SCContentFilter(desktopIndependentWindow: window)
        case .display(let id):
            guard let display = content.displays.first(where: { $0.displayID == id }) else { throw RecordError.sourceGone }
            let filter = SCContentFilter(
                display: display, excludingApplications: content.applications.filter { job.hiddenProcesses.contains($0.processID) },
                exceptingWindows: content.windows.filter { job.shownWindows.contains($0.windowID) })
            filter.includeMenuBar = true
            return filter
        }
    }

    private static func configuration(_ job: RecordJob) -> SCStreamConfiguration {
        let configuration = SCStreamConfiguration()
        configuration.width = job.width
        configuration.height = job.height
        if let area = job.area { configuration.sourceRect = area }
        configuration.scalesToFit = true
        configuration.captureResolution = .best
        configuration.minimumFrameInterval = CMTime(value: 1, timescale: CMTimeScale(job.framesPerSecond))
        configuration.queueDepth = buffers
        // The encoder takes this as it is, and it needs less than half of the memory of BGRA.
        configuration.pixelFormat = kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange
        configuration.colorSpaceName = CGColorSpace.sRGB
        configuration.colorMatrix = kCVImageBufferYCbCrMatrix_ITU_R_709_2
        configuration.showsCursor = job.showsPointer
        configuration.ignoreShadowsSingleWindow = true
        configuration.capturesAudio = job.capturesSystemSound
        configuration.excludesCurrentProcessAudio = true
        if let microphone = job.microphone {
            configuration.captureMicrophone = true
            if !microphone.isEmpty { configuration.microphoneCaptureDeviceID = microphone }
        }
        return configuration
    }
}

private final class Receiver: NSObject, SCStreamOutput, SCStreamDelegate, Sendable {
    private let queue: DispatchQueue
    private let receive: @Sendable (StreamEvent) -> Void

    init(_ queue: DispatchQueue, _ receive: @escaping @Sendable (StreamEvent) -> Void) {
        self.queue = queue
        self.receive = receive
    }

    func stream(_ stream: SCStream, didOutputSampleBuffer sample: CMSampleBuffer, of type: SCStreamOutputType) {
        guard sample.isValid else { return }
        switch type {
        // Without a picture it only says that nothing has changed.
        case .screen: if sample.imageBuffer != nil { receive(.picture(sample)) }
        case .audio: receive(.sound(sample, .system))
        case .microphone: receive(.sound(sample, .microphone))
        @unknown default: break
        }
    }

    /// Comes on any thread.
    func stream(_ stream: SCStream, didStopWithError error: any Error) {
        let ending: RecordEnding = switch (error as? SCStreamError)?.code {
        case .userStopped: .stoppedByUser
        case .noDisplayList, .noWindowList, .noCaptureSource, .systemStoppedStream: .sourceGone
        default: .failed
        }
        queue.async { [receive] in receive(.end(ending)) }
    }
}
