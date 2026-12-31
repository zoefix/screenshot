import CoreGraphics
import Foundation
import IOSurface

/// The service that records the screen, and the only one that may use the microphone, the camera and the keyboard. Each
/// connection has one recording, one camera and one replay at a time. Whatever it has begun ends with it, and the service
/// ends with the last one and takes its buffers along.
@objc public protocol RecorderProtocol {
    /// Replies at once, whatever the service is doing.
    func ping(reply: @escaping @Sendable () -> Void)

    // What the user allows. All of it belongs to the app, not to the service.

    /// Asks the user for the microphone unless that has happened before. The reply says whether it may be used.
    func requestMicrophone(reply: @escaping @Sendable (Bool) -> Void)

    /// The same for the camera.
    func requestCamera(reply: @escaping @Sendable (Bool) -> Void)

    /// The same for the keys that are pressed. The system only tells the user where to allow it, so the first reply is no.
    func requestKeys(reply: @escaping @Sendable (Bool) -> Void)

    /// `RecorderPermissions` as JSON, without asking anybody.
    func permissions(reply: @escaping @Sendable (Data?) -> Void)

    /// `CaptureDevices` as JSON.
    func devices(reply: @escaping @Sendable (Data?) -> Void)

    // A recording.

    /// Gets everything ready: the pictures and sounds come in, but nothing is written. `job` is a `RecordJob` as JSON. The
    /// reply has the reason if that is not possible. Takes the place of a recording that has not begun.
    func prepare(_ job: Data, reply: @escaping @Sendable (String?) -> Void)

    /// The movie begins now, with what is on the screen. The reply comes when its first picture is written, or with the
    /// reason there is none.
    func start(reply: @escaping @Sendable (String?) -> Void)

    /// What happens during a pause is not part of the movie.
    func setPaused(_ isPaused: Bool, reply: @escaping @Sendable () -> Void)

    /// `windows` is a list of numbers as JSON. It takes the place of `RecordJob.shownWindows`.
    func show(windows: Data)

    /// Writes silence instead of these sounds from now on, a list of `RecordResult.Sound` as JSON.
    func mute(_ sounds: Data)

    /// Finishes the movie. The reply has a `RecordResult` as JSON and the first picture in small, or the reason there is
    /// no movie.
    func stop(reply: @escaping @Sendable (Data?, IOSurface?, String?) -> Void)

    /// Stops and deletes what there is.
    func discard(reply: @escaping @Sendable () -> Void)

    // What is shown next to the pointer in a recording.

    /// Hands on what a camera sees until the connection ends, or another camera. An empty identifier stands for the one the
    /// system prefers.
    func watch(camera: String)

    /// Hands on which keys are pressed, `keys` being `ShownKeys`. The reply says whether the user allows that.
    func watch(keys: String, reply: @escaping @Sendable (Bool) -> Void)

    // A replay.

    /// Keeps the last seconds of a display until the connection ends. `job` is a `ReplayJob` as JSON. The reply has the
    /// reason if that is not possible.
    func startReplay(_ job: Data, reply: @escaping @Sendable (String?) -> Void)

    /// Makes a movie of what has been kept, in the folder of this bookmark, and goes on meanwhile. The reply is that of
    /// `stop`, with the last picture instead of the first.
    func saveReplay(in folder: Data, reply: @escaping @Sendable (Data?, IOSurface?, String?) -> Void)
}

/// What the service tells the app without being asked.
@objc public protocol RecorderObserver {
    /// A `RecordProgress` as JSON, a few times per second. Before a recording begins it only has the loudness of the sounds.
    func recordingProgressed(_ progress: Data)

    /// The recording is over although nobody has stopped it. `ending` is a `RecordEnding`; the rest is what `stop` would
    /// have replied, or nil if nothing is left.
    func recordingEnded(_ ending: String, result: Data?, poster: IOSurface?)

    /// What the camera sees, BGRA. The next picture comes after `taken` was called, so none ever has to wait.
    func cameraSees(_ picture: IOSurface, taken: @escaping @Sendable () -> Void)

    /// There is no picture any more, because the camera was unplugged or does not work.
    func cameraWasLost()

    /// A `KeyStroke` as JSON.
    func keyWasPressed(_ stroke: Data)

    /// The replay is over although nobody has stopped it. `ending` is a `RecordEnding`.
    func replayEnded(_ ending: String)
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

    /// The sounds it asks for, in the order of their tracks.
    public var sounds: [RecordResult.Sound] { (capturesSystemSound ? [.system] : []) + (microphone != nil ? [.microphone] : []) }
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
