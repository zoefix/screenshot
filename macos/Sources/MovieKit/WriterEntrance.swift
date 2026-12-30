import AVFoundation

/// Where one track goes into a movie. `append` of the system can wait forever: what would wake it up, that there is room again or
/// that the writer is canceled, may happen just before it begins to wait. Whoever asks again and again cannot miss anything.
package struct WriterEntrance<Receiver>: @unchecked Sendable {
    // Any thread may read its status, and nothing else is done with it.
    private let writer: AVAssetWriter
    // Only the task that writes the track uses it.
    private let receiver: Receiver

    private func offer(_ isTaken: () throws -> Bool) async throws {
        while try !isTaken() {
            guard writer.status == .writing else { throw writer.error ?? CancellationError() }
            try await Task.sleep(for: .milliseconds(2), tolerance: .milliseconds(1))
        }
    }
}

extension WriterEntrance where Receiver == AVAssetWriterInput.SampleBufferReceiver {
    package init(_ writer: AVAssetWriter, samples input: AVAssetWriterInput) {
        self.init(writer: writer, receiver: writer.inputReceiver(for: input))
    }

    package func append(_ sample: CMReadySampleBuffer<CMSampleBuffer.DynamicContent>) async throws {
        try await offer { try receiver.appendImmediately(sample) }
    }

    package func finish() { receiver.finish() }
}

extension WriterEntrance where Receiver == AVAssetWriterInput.PixelBufferReceiver {
    package init(_ writer: AVAssetWriter, pictures input: AVAssetWriterInput) {
        self.init(writer: writer, receiver: writer.inputPixelBufferReceiver(for: input, pixelBufferAttributes: nil))
    }

    package func append(_ picture: CVReadOnlyPixelBuffer, at time: CMTime) async throws {
        try await offer { try receiver.appendImmediately(picture, with: time) }
    }

    package func finish() { receiver.finish() }
}

typealias SampleEntrance = WriterEntrance<AVAssetWriterInput.SampleBufferReceiver>
typealias PictureEntrance = WriterEntrance<AVAssetWriterInput.PixelBufferReceiver>
