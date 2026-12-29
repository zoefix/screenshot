import Foundation
import ScreenshotKit

/// The XPC side: accepts only the app itself. All of its connections share one queue.
public final class ReaderService: NSObject, NSXPCListenerDelegate, Sendable {
    private let queue = RequestQueue()

    public static func run() -> Never {
        let service = ReaderService(), listener = NSXPCListener.service()
        listener.delegate = service
        withExtendedLifetime(service) { listener.resume() }
        exit(0)
    }

    public func listener(_ listener: NSXPCListener, shouldAcceptNewConnection connection: NSXPCConnection) -> Bool {
        let session = ReaderSession(queue: queue), lifetime = queue.lifetime
        // Every connection for itself: the listener of a service cannot do it for all, asking it to ends the process.
        connection.setCodeSigningRequirement(PeerRequirement.text(for: AppIdentity.bundleID))
        connection.exportedInterface = NSXPCInterface(with: (any ReaderProtocol).self)
        connection.exportedObject = session
        connection.invalidationHandler = {
            session.end()
            lifetime.touch()
        }
        lifetime.follow(connection.processIdentifier)
        lifetime.touch()
        connection.resume()
        return true
    }
}
