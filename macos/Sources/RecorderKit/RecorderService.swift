import Foundation
import ScreenshotKit
import Synchronization

/// The XPC side: accepts only the app itself and ends the process once nobody is connected.
public final class RecorderService: NSObject, NSXPCListenerDelegate, Sendable {
    private let connections = Mutex(0)

    public static func run() -> Never {
        // Usually there is only one such process. Another one would lose what it has kept so far, and goes on.
        Replay.removeLeftovers()
        let service = RecorderService(), listener = NSXPCListener.service()
        listener.delegate = service
        withExtendedLifetime(service) { listener.resume() }
        exit(0)
    }

    public func listener(_ listener: NSXPCListener, shouldAcceptNewConnection connection: NSXPCConnection) -> Bool {
        connection.remoteObjectInterface = NSXPCInterface(with: (any RecorderObserver).self)
        let session = RecorderSession(observer: connection.remoteObjectProxy as? any RecorderObserver)
        // The listener of a service cannot check its peers, so every connection does.
        connection.setCodeSigningRequirement(PeerRequirement.text(for: AppIdentity.bundleID))
        connection.exportedInterface = NSXPCInterface(with: (any RecorderProtocol).self)
        connection.exportedObject = session
        connection.invalidationHandler = { [weak self] in
            Task {
                // The app is gone. What has been recorded so far should not be.
                await session.end()
                self?.disconnected()
            }
        }
        connections.withLock { $0 += 1 }
        connection.resume()
        return true
    }

    private func disconnected() {
        connections.withLock { $0 -= 1 }
        DispatchQueue.global().asyncAfter(deadline: .now() + 0.5) { [self] in
            if connections.withLock({ $0 }) == 0 { exit(0) }
        }
    }
}
