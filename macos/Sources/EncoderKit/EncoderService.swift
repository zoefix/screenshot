import Foundation
import ScreenshotKit
import Synchronization

/// The XPC side: accepts only the app itself and ends the process once nobody is connected.
public final class EncoderService: NSObject, NSXPCListenerDelegate, Sendable {
    private let connections = Mutex(0)

    public static func run() -> Never {
        let service = EncoderService(), listener = NSXPCListener.service()
        listener.delegate = service
        withExtendedLifetime(service) { listener.resume() }
        exit(0)
    }

    public func listener(_ listener: NSXPCListener, shouldAcceptNewConnection connection: NSXPCConnection) -> Bool {
        let session = EncoderSession()
        // The listener of a service cannot check its peers, so every connection does. The first message of a stranger
        // ends it.
        connection.setCodeSigningRequirement(PeerRequirement.text(for: AppIdentity.bundleID))
        connection.exportedInterface = NSXPCInterface(with: (any EncoderProtocol).self)
        connection.exportedObject = session
        connection.invalidationHandler = { [weak self] in
            session.end()
            self?.disconnected()
        }
        connections.withLock { $0 += 1 }
        connection.resume()
        return true
    }

    private func disconnected() {
        connections.withLock { $0 -= 1 }
        // The system's encoders keep their buffers until the process ends, so it ends.
        DispatchQueue.global().asyncAfter(deadline: .now() + 1) { [self] in
            if connections.withLock({ $0 }) == 0 { exit(0) }
        }
    }
}
