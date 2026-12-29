import Foundation
import IOSurface
import ScreenshotKit
import Synchronization

/// The XPC side: accepts only the app itself and ends the process once nobody is connected.
public final class EncoderService: NSObject, NSXPCListenerDelegate, EncoderProtocol, Sendable {
    private let connections = Mutex(0)
    private let requirement = PeerRequirement.text(for: AppIdentity.bundleID)

    public static func run() -> Never {
        let service = EncoderService(), listener = NSXPCListener.service()
        listener.delegate = service
        withExtendedLifetime(service) { listener.resume() }
        exit(0)
    }

    public func listener(_ listener: NSXPCListener, shouldAcceptNewConnection connection: NSXPCConnection) -> Bool {
        // Every connection for itself: the listener of a service cannot do it for all, asking it to ends the process.
        connection.setCodeSigningRequirement(requirement)
        connection.exportedInterface = NSXPCInterface(with: (any EncoderProtocol).self)
        connection.exportedObject = self
        connection.invalidationHandler = { [weak self] in self?.disconnected() }
        connections.withLock { $0 += 1 }
        connection.resume()
        return true
    }

    public func encode(_ surface: IOSurface, job: Data, reply: @escaping @Sendable (Data?, String?) -> Void) {
        answer(reply) { try ImageFileWriter.write(surface, job: JSONDecoder().decode(EncodeJob.self, from: job)) }
    }

    public func convert(_ image: Data, job: Data, reply: @escaping @Sendable (Data?, String?) -> Void) {
        answer(reply) { try ImageFileWriter.convert(image, job: JSONDecoder().decode(EncodeJob.self, from: job)) }
    }

    private func answer(_ reply: (Data?, String?) -> Void, _ work: () throws -> Data) {
        do { reply(try work(), nil) } catch { reply(nil, String(describing: error)) }
    }

    private func disconnected() {
        connections.withLock { $0 -= 1 }
        // The system's encoders keep their buffers until the process ends, so it ends.
        DispatchQueue.global().asyncAfter(deadline: .now() + 1) { [self] in
            if connections.withLock({ $0 }) == 0 { exit(0) }
        }
    }
}
