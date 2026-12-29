import AVFoundation
import ScreenshotKit

/// Listens to a microphone without recording it, so that people see before they begin whether it hears them.
/// Everything but the beginning and the end happens on the queue.
final class MicrophoneListener: NSObject, AVCaptureAudioDataOutputSampleBufferDelegate, @unchecked Sendable {
    private static let pulse = 0.08

    private let session = AVCaptureSession()
    private let queue = DispatchQueue(label: AppIdentity.recorderBundleID + ".listening", qos: .userInitiated)
    private let report: @Sendable (Double) -> Void
    private var meter = LevelMeter()
    private var reported = 0.0

    /// An empty identifier stands for the microphone the system uses. Nil when there is none.
    init?(_ identifier: String, report: @escaping @Sendable (Double) -> Void) {
        guard let device = identifier.isEmpty ? AVCaptureDevice.default(for: .audio) : AVCaptureDevice(uniqueID: identifier),
              let input = try? AVCaptureDeviceInput(device: device), session.canAddInput(input) else { return nil }
        self.report = report
        super.init()
        let output = AVCaptureAudioDataOutput()
        output.audioSettings = [
            AVFormatIDKey: kAudioFormatLinearPCM, AVLinearPCMBitDepthKey: 32, AVLinearPCMIsFloatKey: true, AVLinearPCMIsBigEndianKey: false,
            AVLinearPCMIsNonInterleaved: false,
        ]
        output.setSampleBufferDelegate(self, queue: queue)
        guard session.canAddOutput(output) else { return nil }
        session.addInput(input)
        session.addOutput(output)
        queue.async { [session] in session.startRunning() }
    }

    func stop() { queue.async { [session] in session.stopRunning() } }

    func captureOutput(_ output: AVCaptureOutput, didOutput sample: CMSampleBuffer, from connection: AVCaptureConnection) {
        meter.listen(to: sample)
        let now = ProcessInfo.processInfo.systemUptime
        guard now - reported >= Self.pulse else { return }
        reported = now
        report(meter.take())
    }
}
