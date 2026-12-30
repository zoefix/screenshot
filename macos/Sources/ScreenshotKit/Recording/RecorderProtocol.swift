import CoreGraphics
import Foundation
import IOSurface

/// The service that records the screen. Each connection has one recording. The service ends with it and takes its
/// buffers along.
@objc public protocol RecorderProtocol {
    /// Asks the user for the microphone unless that has happened before. The reply says whether it may be used.
    func requestMicrophone(reply: @escaping @Sendable (Bool) -> Void)

    /// Reports how loud a microphone is before anything is recorded, until the recording starts or the connection ends.
    /// The identifier is that of `RecordJob.microphone`.
    func listen(to microphone: String)

    /// `job` is a `RecordJob` as JSON. The reply has the reason if it cannot begin. The movie begins with the first
    /// picture of the screen, a moment later.
    func start(_ job: Data, reply: @escaping @Sendable (String?) -> Void)

    /// What happens during a pause is not part of the movie.
    func setPaused(_ isPaused: Bool, reply: @escaping @Sendable () -> Void)

    /// Finishes the movie. The reply has a `RecordResult` as JSON and the first picture in small, or the reason there is
    /// no movie.
    func stop(reply: @escaping @Sendable (Data?, IOSurface?, String?) -> Void)

    /// Stops and deletes what there is.
    func discard(reply: @escaping @Sendable () -> Void)
}

/// What the service tells the app without being asked.
@objc public protocol RecorderObserver {
    /// A `RecordProgress` as JSON, a few times per second.
    func recordingProgressed(_ progress: Data)

    /// From 0 to 1, while the service only listens.
    func heard(_ level: Double)

    /// The recording is over although nobody has stopped it. `ending` is a `RecordEnding`; the rest is what `stop` would
    /// have replied, or nil if nothing is left.
    func recordingEnded(_ ending: String, result: Data?, poster: IOSurface?)
}

public enum VideoCodec: String, Codable, Sendable, CaseIterable { case h264, hevc }

public struct RecordJob: Codable, Sendable, Equatable {
    public enum Source: Codable, Sendable, Equatable {
        case display(CGDirectDisplayID)
        /// The window alone, wherever it moves.
        case window(CGWindowID)
    }

    public var source: Source
    /// The part of the display in points, from its top left corner. Nil means all of it.
    public var area: CGRect?
    /// Of the movie, in pixels. Even numbers.
    public var width: Int
    public var height: Int
    public var framesPerSecond: Int
    public var codec: VideoCodec
    public var capturesSystemSound: Bool
    /// The unique identifier of the microphone, an empty text for the one the system uses, or nil for none.
    public var microphone: String?
    public var showsPointer: Bool
    /// Processes whose windows and sounds are left out, and windows of them that belong into the picture nevertheless.
    public var hiddenProcesses: [Int32]
    public var shownWindows: [CGWindowID]
    /// Leads to the folder for the movie. A plain bookmark gives a sandboxed process access to it.
    public var folder: Data

    public init(
        source: Source, area: CGRect? = nil, width: Int, height: Int, framesPerSecond: Int = 60, codec: VideoCodec = .h264,
        capturesSystemSound: Bool = false, microphone: String? = nil, showsPointer: Bool = true, hiddenProcesses: [Int32] = [],
        shownWindows: [CGWindowID] = [], folder: Data
    ) {
        self.source = source
        self.area = area
        self.width = width
        self.height = height
        self.framesPerSecond = framesPerSecond
        self.codec = codec
        self.capturesSystemSound = capturesSystemSound
        self.microphone = microphone
        self.showsPointer = showsPointer
        self.hiddenProcesses = hiddenProcesses
        self.shownWindows = shownWindows
        self.folder = folder
    }
}

public struct RecordProgress: Codable, Sendable, Equatable {
    /// Of the movie, without pauses.
    public var seconds: Double
    public var bytes: Int64
    /// The loudest moment since the last time, from 0 to 1. Nil when this sound is not recorded.
    public var systemLevel: Double?
    public var microphoneLevel: Double?

    public init(seconds: Double, bytes: Int64, systemLevel: Double? = nil, microphoneLevel: Double? = nil) {
        self.seconds = seconds
        self.bytes = bytes
        self.systemLevel = systemLevel
        self.microphoneLevel = microphoneLevel
    }
}

public struct RecordResult: Codable, Sendable, Equatable {
    public enum Sound: String, Codable, Sendable, CaseIterable { case system, microphone }

    /// The name of the movie in the folder of the job.
    public var file: String
    public var seconds: Double
    public var bytes: Int64
    public var width: Int
    public var height: Int
    /// The sound tracks of the movie, in their order.
    public var sounds: [Sound]

    public init(file: String, seconds: Double, bytes: Int64, width: Int, height: Int, sounds: [Sound]) {
        self.file = file
        self.seconds = seconds
        self.bytes = bytes
        self.width = width
        self.height = height
        self.sounds = sounds
    }
}

/// Why a recording is over although nobody has stopped it in the app.
public enum RecordEnding: String, Codable, Sendable {
    /// In the menu of the system.
    case stoppedByUser
    /// The window was closed, or the display is gone.
    case sourceGone
    case diskFull
    case failed
}
