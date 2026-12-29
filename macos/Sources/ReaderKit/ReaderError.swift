import Foundation

/// Why there is no result. Says nothing about what was in the image.
enum ReaderError: Error, Equatable {
    /// Not what the app would send.
    case badInput
    case failed

    /// What the app may write into its log. The words of the system's errors stay here, only their numbers get out.
    static func reason(for error: any Error) -> String {
        if let error = error as? ReaderError { return String(describing: error) }
        if error is CancellationError { return "cancelled" }
        let error = error as NSError
        return "\(error.domain) \(error.code)"
    }
}
