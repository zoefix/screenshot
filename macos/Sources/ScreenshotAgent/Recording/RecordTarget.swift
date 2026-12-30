import CoreGraphics
import Foundation
import ScreenshotKit

/// What is recorded: an area of one display, or all of it.
nonisolated struct RecordTarget: Sendable, Equatable {
    var display: Display
    /// In desktop points, on whole pixels.
    var area: CGRect
    var appName: String?

    var isWholeDisplay: Bool { area == display.frame }

    /// All of a display.
    init(whole display: Display) {
        self.display = display
        area = display.frame
    }

    /// The part on the display that has most of the selection. Nil when that is next to nothing.
    init?(_ selection: Selection) {
        func share(_ display: Display) -> CGFloat {
            let part = display.frame.intersection(selection.rect)
            return part.isNull ? 0 : part.width * part.height
        }
        guard let display = selection.displays.max(by: { share($0) < share($1) }) else { return nil }
        let pixels = display.pixels(of: selection.rect.intersection(display.frame))
        guard pixels.width >= 32, pixels.height >= 32 else { return nil }
        self.display = display
        appName = selection.appName
        area = CGRect(
            x: display.frame.minX + pixels.minX / display.scale, y: display.frame.minY + pixels.minY / display.scale,
            width: pixels.width / display.scale, height: pixels.height / display.scale)
    }

    /// Of the movie in pixels: even numbers that the encoder can do, `reduced` with one pixel per point.
    func size(for codec: VideoCodec, reduced: Bool) -> (width: Int, height: Int) {
        let scale = reduced ? 1 : display.scale, limits: (long: CGFloat, short: CGFloat) = codec == .h264 ? (4096, 2304) : (8192, 4320)
        let long = max(area.width, area.height) * scale, short = min(area.width, area.height) * scale
        let factor = min(1, limits.long / long, limits.short / short) * scale
        func even(_ length: CGFloat) -> Int { max(Int((length * factor / 2).rounded(.down)) * 2, 2) }
        return (even(area.width), even(area.height))
    }
}

/// What the user wants of a recording.
nonisolated struct RecordOptions: Sendable, Equatable {
    var format: RecordFormat
    var framesPerSecond: Int
    var isReduced: Bool
    var hasSystemSound: Bool
    /// An empty text for the microphone the system uses.
    var microphone: String?
    var showsPointer: Bool

    @MainActor
    init(_ preferences: Preferences) {
        format = preferences[Key.recordFormat]
        framesPerSecond = preferences[Key.recordRate].clamped(to: 5...120)
        isReduced = preferences[Key.recordScale] == .single
        hasSystemSound = preferences[Key.recordSystemSound]
        microphone = preferences[Key.recordMicrophone] ? preferences[Key.microphone] : nil
        showsPointer = preferences[Key.recordPointer]
    }

    /// Without what the user does not allow: asking for it would bring up a question of the system while something is recorded.
    @MainActor
    static func allowed(_ preferences: Preferences) -> RecordOptions {
        var options = RecordOptions(preferences)
        if preferences[Key.microphonePermission] != .granted { options.microphone = nil }
        return options
    }

    /// Animations are silent, and more pictures than they can show would only cost time.
    private var isAnimation: Bool { format.movie.isAnimation }

    func job(for target: RecordTarget, folder: Data, hidden: [Int32], shown: [CGWindowID]) -> RecordJob {
        let codec: VideoCodec = format == .hevc ? .hevc : .h264, size = target.size(for: codec, reduced: isReduced || isAnimation)
        return RecordJob(
            source: .display(target.display.id),
            area: target.isWholeDisplay ? nil : target.area.offsetBy(dx: -target.display.frame.minX, dy: -target.display.frame.minY),
            width: size.width, height: size.height, framesPerSecond: isAnimation ? 30 : framesPerSecond, codec: codec,
            capturesSystemSound: hasSystemSound && !isAnimation, microphone: isAnimation ? nil : microphone, showsPointer: showsPointer,
            hiddenProcesses: hidden, shownWindows: shown, folder: folder)
    }

    /// What has to happen to the movie before it is ready to be sent, or nil when it is ready already.
    func conversion(of result: RecordResult) -> MovieJob? {
        if isAnimation { return MovieJob(format: format.movie, width: min(result.width, 1200), framesPerSecond: 15) }
        // Most players play only the first sound track.
        return result.sounds.count > 1 ? MovieJob(format: format.movie) : nil
    }
}
