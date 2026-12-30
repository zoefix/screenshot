import Foundation

/// Finds text and codes. The app asks the reader service, Studio starts the reader for itself, and checks bring results
/// of their own.
public protocol TextReading: Sendable {
    func read(_ bitmap: Bitmap, job: ReadJob) async throws -> ReadResult
    /// Somebody is about to need it.
    func warmUp() async
}

extension TextReading {
    public func warmUp() async {}
}

/// Why there is no result. Says nothing about what was in the image.
public enum ReadingError: Error, Equatable {
    /// The reader is gone, or it has refused.
    case service(String)
    /// It has ended without an answer.
    case lost
}

/// What the reader gets when it is started for a single picture. The pixels are in the file it has instead of a
/// keyboard: BGRA, row after row without anything between them. The result goes where other programs print text.
public struct ReadOrder: Codable, Sendable {
    public static let argument = "--read"

    public var width: Int
    public var height: Int
    public var job: ReadJob

    public init(width: Int, height: Int, job: ReadJob) {
        self.width = width
        self.height = height
        self.job = job
    }
}
