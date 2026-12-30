import Foundation
import ScreenshotKit

/// Finds text and codes in the reader service.
nonisolated struct ReaderClient: TextReading {
    func read(_ bitmap: Bitmap, job: ReadJob) async throws -> ReadResult {
        let description = try JSONEncoder().encode(job)
        let data: Data = try await ReaderRequest.send { $0.read(bitmap.surface, job: description, reply: $1.reply) }
        // The error of the decoder would quote the text.
        guard let result = try? JSONDecoder().decode(ReadResult.self, from: data) else {
            throw ReadingError.service("unknown result")
        }
        return result
    }

    /// Returns when the system has all of its models ready, which takes a minute or two after an installation, or when
    /// there is nothing more to wait for.
    func prepare() async {
        var step = 0
        while await prepare(step: step) == false { step += 1 }
    }

    /// Starts the service, for somebody who is about to need it.
    func warmUp() async { _ = await prepare(step: 0) }

    /// Whether that was the last step, or nil when the service did not answer.
    private func prepare(step: Int) async -> Bool? {
        try? await ReaderRequest.send { (service: any ReaderProtocol, answer: FirstAnswer<Bool>) in
            service.prepare(step: step) { answer.succeed($0) }
        }
    }
}
