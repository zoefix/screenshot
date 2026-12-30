import Foundation
import ScreenshotKit

/// The XPC side: accepts only the app itself and ends the process once nobody is connected.
public final class EncoderService: NSObject, NSXPCListenerDelegate, Sendable {
    /// The system's encoders keep their buffers until the process ends, so it ends.
    private let visits = ServiceVisits(rest: 1)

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
        connection.invalidationHandler = { [visits] in
            session.end()
            visits.leave()
        }
        visits.arrive()
        connection.resume()
        return true
    }
}
