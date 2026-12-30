import AVFoundation

/// Writes what is to be heard of a movie into a file of its own.
struct SoundFileWriter {
    let source: MovieSource
    let isCompressed: Bool
    let file: URL
    let progress: @Sendable (Double) -> Void

    func write() async throws {
        // Reading blocks its thread, see MovieFileWriter.
        try await withTaskExecutorPreference(MovieFileWriter.queue("sound")) { try await copy() }
    }

    private func copy() async throws {
        guard let (reader, provider) = try source.sound() else { throw MovieError.badInput }
        let writer = try AVAssetWriter(outputURL: file, fileType: isCompressed ? .m4a : .wav)
        let settings = isCompressed ? VideoFormat.sound : VideoFormat.plainSound
        let entrance = WriterEntrance(writer, samples: AVAssetWriterInput(mediaType: .audio, outputSettings: settings))
        do {
            try writer.start()
            writer.startSession(atSourceTime: .zero)
            while let sample = try await provider.next() {
                try Task.checkCancellation()
                progress(min(max(sample.presentationTimeStamp.seconds / source.duration.seconds, 0), 1))
                try await entrance.append(sample)
            }
            entrance.finish()
            await writer.finishWriting()
            guard writer.status == .completed else { throw writer.error ?? MovieError.failed }
        } catch {
            if writer.status == .writing { writer.cancelWriting() }
            throw error
        }
        withExtendedLifetime(reader) {}
    }
}
