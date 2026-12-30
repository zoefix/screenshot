import Foundation
import IOSurface
import ScreenshotKit
import Synchronization

/// What one connection asks for, one request after the other. Its long capture ends with it.
final class EncoderSession: NSObject, EncoderProtocol, Sendable {
    /// Far more than a job with a color profile needs.
    private static let longestJob = 1 << 24

    /// Keeps the work off the queue that receives the messages. Whatever a request leaves behind goes away with it.
    private let queue = DispatchQueue(
        label: AppIdentity.encoderBundleID + ".work", qos: .userInitiated, autoreleaseFrequency: .workItem)
    private let capture = Mutex<LongCapture?>(nil)

    func encode(_ surface: IOSurface, job: Data, reply: @escaping @Sendable (Data?, String?) -> Void) {
        answer(reply) { try ImageFileWriter.write(surface, job: Self.read(job)) }
    }

    func convert(_ image: Data, job: Data, reply: @escaping @Sendable (Data?, String?) -> Void) {
        answer(reply) { try ImageFileWriter.convert(image, job: Self.read(job)) }
    }

    func decode(_ image: Data, reply: @escaping @Sendable (IOSurface?, Data?, String?) -> Void) {
        queue.async {
            do {
                let (picture, description) = try ImageFileReader.read(image)
                reply(picture.surface, try JSONEncoder().encode(description), nil)
            } catch {
                reply(nil, nil, String(describing: error))
            }
        }
    }

    func beginStitching(_ job: Data, reply: @escaping @Sendable (String?) -> Void) {
        queue.async { [self] in
            do {
                let job: StitchJob = try Self.read(job)
                try capture.withLock { capture in
                    guard capture == nil else { throw EncoderError.badInput }
                    capture = try LongCapture(job)
                }
                reply(nil)
            } catch {
                reply(String(describing: error))
            }
        }
    }

    func addToStitching(_ surface: IOSurface, reply: @escaping @Sendable (Data?, String?) -> Void) {
        answer(reply) { [self] in
            let progress = try capture.withLock { capture in
                guard let capture else { throw EncoderError.badInput }
                return try capture.add(surface)
            }
            return try JSONEncoder().encode(progress)
        }
    }

    func previewStitching(size: CGSize, reply: @escaping @Sendable (IOSurface?) -> Void) {
        queue.async { [self] in
            let preview = try? capture.withLock { try $0?.preview(fitting: size).surface }
            reply(preview)
        }
    }

    func finishStitching(_ job: Data, backdrop: IOSurface?, reply: @escaping @Sendable (Data?, String?) -> Void) {
        answer(reply) { [self] in
            let export: StitchExport = try Self.read(job)
            return try capture.withLock { capture in
                guard let capture else { throw EncoderError.badInput }
                return try capture.finish(export, backdrop: backdrop)
            }
        }
    }

    /// Lets go of the long capture and its file, as soon as nothing works on it any more.
    func end() {
        queue.async { [self] in capture.withLock { $0 = nil } }
    }

    private func answer(
        _ reply: @escaping @Sendable (Data?, String?) -> Void, _ work: @escaping @Sendable () throws -> Data
    ) {
        queue.async {
            do { reply(try work(), nil) } catch { reply(nil, String(describing: error)) }
        }
    }

    private static func read<Job: Decodable>(_ data: Data) throws -> Job {
        guard data.count <= longestJob, let job = try? JSONDecoder().decode(Job.self, from: data) else {
            throw EncoderError.badInput
        }
        return job
    }
}
