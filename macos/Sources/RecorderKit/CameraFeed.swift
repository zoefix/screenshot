import AVFoundation
import IOSurface
import ScreenshotKit

/// Hands on what a camera sees, one picture at a time and never a copy. Everything but the beginning happens on the queue.
final class CameraFeed: NSObject, AVCaptureVideoDataOutputSampleBufferDelegate, @unchecked Sendable {
    /// Between two pictures, in seconds: a little less than a thirtieth, because they never come at even distances. The
    /// camera itself keeps its settings, for other apps may be using it.
    private static let pause = 0.028
    /// Before it is tried again after an error, in seconds.
    private static let recovery = 3.0

    private let session = AVCaptureSession()
    private let queue = DispatchQueue(label: AppIdentity.recorderBundleID + ".camera", qos: .userInteractive, autoreleaseFrequency: .workItem)
    private let identifier: String
    private let show: @Sendable (IOSurface, @escaping @Sendable () -> Void) -> Void
    private let lose: @Sendable () -> Void

    private var observers: [any NSObjectProtocol] = []
    private var isStopped = false
    /// The picture on its way to the app and the one on the screen. The camera cannot draw over them as long as they are here.
    private var sent: CMSampleBuffer?
    private var shown: CMSampleBuffer?
    private var last = -Double.infinity

    /// An empty identifier stands for the camera the system prefers. `lose` is called each time there is no picture any more.
    init(
        _ identifier: String, show: @escaping @Sendable (IOSurface, @escaping @Sendable () -> Void) -> Void, lose: @escaping @Sendable () -> Void
    ) {
        self.identifier = identifier
        self.show = show
        self.lose = lose
        super.init()
        queue.async { [self] in
            observe()
            open()
        }
    }

    /// The light of the camera goes out at once.
    func stop() {
        queue.async { [self] in
            isStopped = true
            observers.forEach { NotificationCenter.default.removeObserver($0) }
            observers = []
            close()
        }
    }

    // MARK: The camera

    private func open() {
        guard !isStopped, session.inputs.isEmpty else { return }
        let usual = AVCaptureDevice.systemPreferredCamera ?? AVCaptureDevice.default(for: .video)
        let device = identifier.isEmpty ? usual : AVCaptureDevice(uniqueID: identifier)
        let output = AVCaptureVideoDataOutput()
        output.videoSettings = [kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA]
        output.setSampleBufferDelegate(self, queue: queue)
        guard let device, let input = try? AVCaptureDeviceInput(device: device), session.canAddInput(input), session.canAddOutput(output) else {
            return lose()
        }
        session.beginConfiguration()
        session.addInput(input)
        session.addOutput(output)
        session.sessionPreset = session.canSetSessionPreset(.hd1280x720) ? .hd1280x720 : .high
        session.commitConfiguration()
        session.startRunning()
    }

    private func close() {
        session.stopRunning()
        session.inputs.forEach(session.removeInput)
        session.outputs.forEach(session.removeOutput)
        (sent, shown) = (nil, nil)
    }

    private func observe() {
        let center = NotificationCenter.default
        observers = [
            center.addObserver(forName: AVCaptureDevice.wasDisconnectedNotification, object: nil, queue: nil) { [weak self] notification in
                guard let id = (notification.object as? AVCaptureDevice)?.uniqueID else { return }
                self?.queue.async { [weak self] in self?.disconnected(id) }
            },
            center.addObserver(forName: AVCaptureDevice.wasConnectedNotification, object: nil, queue: nil) { [weak self] _ in
                self?.queue.async { [weak self] in self?.open() }
            },
            center.addObserver(forName: AVCaptureSession.runtimeErrorNotification, object: session, queue: nil) { [weak self] _ in
                self?.queue.async { [weak self] in self?.failed() }
            },
        ]
    }

    private func disconnected(_ id: String) {
        guard session.inputs.contains(where: { ($0 as? AVCaptureDeviceInput)?.device.uniqueID == id }) else { return }
        close()
        lose()
        // The system may have another one to offer.
        if identifier.isEmpty { open() }
    }

    private func failed() {
        guard !isStopped else { return }
        close()
        lose()
        queue.asyncAfter(deadline: .now() + Self.recovery) { [weak self] in self?.open() }
    }

    // MARK: Pictures

    func captureOutput(_ output: AVCaptureOutput, didOutput sample: CMSampleBuffer, from connection: AVCaptureConnection) {
        let time = sample.presentationTimeStamp.seconds
        // While the app is busy with a picture, those that come are too late.
        guard !isStopped, sent == nil, time - last >= Self.pause, let picture = sample.imageBuffer,
              let surface = CVPixelBufferGetIOSurface(picture)?.takeUnretainedValue() else { return }
        last = time
        sent = sample
        // Toll-free bridging needs the detour through AnyObject.
        show(unsafeDowncast(surface as AnyObject, to: IOSurface.self)) { [weak self] in
            self?.queue.async { [weak self] in self?.taken() }
        }
    }

    private func taken() {
        guard sent != nil else { return }
        (shown, sent) = (sent, nil)
    }
}
