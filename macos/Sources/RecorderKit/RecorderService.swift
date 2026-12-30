import Foundation
import ScreenshotKit

/// The XPC side: accepts only the app itself and ends the process once nobody is connected.
public final class RecorderService: NSObject, NSXPCListenerDelegate, Sendable {
    private let visits = ServiceVisits(rest: 0.5)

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
        connection.invalidationHandler = { [visits] in
            Task {
                // The app is gone. What has been recorded so far should not be.
                await session.end()
                visits.leave()
            }
        }
        visits.arrive()
        connection.resume()
        return true
    }
}
