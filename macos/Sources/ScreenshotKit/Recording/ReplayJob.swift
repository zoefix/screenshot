import Foundation

/// The last seconds of a display, kept all the time.
public struct ReplayJob: Codable, Sendable, Equatable {
    /// What is kept and how. Its folder is not used: that of a movie comes with the request to save it.
    public var recording: RecordJob
    public var seconds: Int

    public init(recording: RecordJob, seconds: Int) {
        self.recording = recording
        self.seconds = seconds
    }
}
