import Foundation
import ScreenshotKit

/// Why an update stopped. The user reads the text of `failure`; `detail` is for the log and never names files.
struct UpdateError: Error, Equatable {
    let failure: UpdateFailure
    let detail: String

    init(_ failure: UpdateFailure, _ detail: String) {
        self.failure = failure
        self.detail = detail
    }

    /// For errors of the system. A full disk and missing permissions have texts of their own, everything else is
    /// `failure`.
    init(_ failure: UpdateFailure, _ context: String, _ error: any Error) {
        let error = error as NSError
        let known = Self.knownFailure(error)
        self.init(known ?? failure, "\(context): \(error.domain) \(error.code)")
    }

    private static func knownFailure(_ error: NSError) -> UpdateFailure? {
        switch (error.domain, error.code) {
        case (NSCocoaErrorDomain, CocoaError.fileWriteOutOfSpace.rawValue): .diskSpace
        case (NSCocoaErrorDomain, CocoaError.fileWriteNoPermission.rawValue): .notWritable
        case (NSCocoaErrorDomain, CocoaError.fileWriteVolumeReadOnly.rawValue): .notWritable
        case (NSPOSIXErrorDomain, Int(ENOSPC)), (NSPOSIXErrorDomain, Int(EDQUOT)): .diskSpace
        case (NSPOSIXErrorDomain, Int(EACCES)), (NSPOSIXErrorDomain, Int(EPERM)): .notWritable
        case (NSPOSIXErrorDomain, Int(EROFS)): .notWritable
        default: (error.userInfo[NSUnderlyingErrorKey] as? NSError).flatMap(knownFailure)
        }
    }
}

extension UpdateError {
    private static let offline: Set<URLError.Code> = [
        .notConnectedToInternet, .dataNotAllowed, .internationalRoamingOff, .cannotFindHost, .dnsLookupFailed,
    ]

    /// Whatever went wrong between this Mac and the server.
    init(network error: any Error, otherwise failure: UpdateFailure) {
        switch error {
        case let error as UpdateError: self = error
        case TransferError.status(let code): self.init(failure, "HTTP \(code)")
        case TransferError.forbidden: self.init(failure, "The server points to an address that is not allowed")
        case TransferError.tooLarge: self.init(failure, "The answer is larger than announced")
        case TransferError.incomplete: self.init(failure, "The answer ended early")
        case let error as URLError where Self.offline.contains(error.code):
            self.init(.offline, "URLError \(error.code.rawValue)")
        default: self.init(failure, "Transfer", error)
        }
    }
}
