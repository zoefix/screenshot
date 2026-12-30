import AVFoundation
import Foundation
import ScreenshotKit
import Synchronization
import Testing
@testable import MovieKit

@Suite(.serialized, .timeLimit(.minutes(3))) struct MovieExporterTests {
    private let folder: TemporaryFolder

    init() throws { folder = try TemporaryFolder() }

    private func export(_ movie: URL, _ job: MovieJob) async throws -> URL {
        let file = folder.url.appending(path: "result-\(UUID().uuidString).\(job.format.fileExtension)")
        try await MovieExporter.export(movie, job, to: file)
        return file
    }

    @Test func twoSoundsBecomeOneAndThePicturesStay() async throws {
        let movie = try await folder.movie(seconds: 2, sounds: 2), before = try await Contents(movie)
        let result = try await Contents(try await export(movie, MovieJob()))
        #expect(before.sounds == 2 && result.sounds == 1 && result.pictures == before.pictures)
        #expect(abs(result.seconds - 2) < 0.1 && result.width == 320 && result.codec == kCMVideoCodecType_H264)
    }

    @Test func aSoundWithoutVolumeIsNotInTheFile() async throws {
        let movie = try await folder.movie(seconds: 1, sounds: 2)
        #expect(try await Contents(try await export(movie, MovieJob(volumes: [0, 0]))).sounds == 0)
        #expect(try await Contents(try await export(movie, MovieJob(volumes: [0, 1.5]))).sounds == 1)
    }

    @Test func whatIsCutOffAtTheBeginningIsNotInTheFile() async throws {
        let movie = try await folder.movie(seconds: 4), result = try await export(movie, MovieJob(start: 1.5, end: 3.5))
        let contents = try await Contents(result)
        #expect(abs(contents.seconds - 2) < 0.1 && (57...62).contains(contents.pictures))
        // The second second begins half a second later.
        let first = try await Contents.brightness(of: result, at: 0.1).left, second = try await Contents.brightness(of: result, at: 0.9).left
        let one = try await Contents.brightness(of: movie, at: 1.5).left, two = try await Contents.brightness(of: movie, at: 2.5).left
        #expect(abs(first - one) < 6 && abs(second - two) < 6 && second > first + 20)
    }

    @Test func cuttingTheEndKeepsThePictures() async throws {
        let movie = try await folder.movie(seconds: 3), result = try await Contents(try await export(movie, MovieJob(end: 1)))
        #expect(abs(result.seconds - 1) < 0.1 && (29...32).contains(result.pictures))
    }

    @Test func playsFaster() async throws {
        let movie = try await folder.movie(seconds: 4), result = try await Contents(try await export(movie, MovieJob(speed: 2)))
        #expect(abs(result.seconds - 2) < 0.1 && result.sounds == 1 && (100...122).contains(result.pictures))
    }

    @Test func cropsAndScales() async throws {
        let movie = try await folder.movie(seconds: 1)
        let result = try await export(movie, MovieJob(crop: CGRect(x: 160, y: 40, width: 160, height: 100), format: .hevc, width: 80))
        let contents = try await Contents(result), brightness = try await Contents.brightness(of: result, at: 0.5)
        #expect(contents.width == 80 && contents.height == 50 && contents.codec == kCMVideoCodecType_HEVC)
        #expect(brightness.left < 8 && brightness.right < 8, "only the black half is left")
    }

    @Test func staysBelowTheLargestSize() async throws {
        let movie = try await folder.movie(seconds: 6, width: 1280, height: 800), limit: Int64 = 250_000
        let result = try await Contents(try await export(movie, MovieJob(largestSize: limit)))
        #expect(result.bytes <= limit && abs(result.seconds - 6) < 0.1)
        await #expect(throws: MovieError.tooLarge) { try await export(movie, MovieJob(largestSize: 5000)) }
    }

    @Test func writesOnlyTheSound() async throws {
        let movie = try await folder.movie(seconds: 2), result = try await Contents(try await export(movie, MovieJob(start: 0.5, format: .m4a)))
        #expect(result.sounds == 1 && result.width == 0 && abs(result.seconds - 1.5) < 0.1)
        let silent = try await folder.movie(seconds: 1, sounds: 0)
        await #expect(throws: MovieError.badInput) { try await export(silent, MovieJob(format: .m4a)) }
    }

    /// Whenever the user changes their mind: at once, or while the pictures or the sound wait for each other.
    @Test func leavesNothingBehindWhenItIsCanceled() async throws {
        // Long enough for the sound to be so far ahead that the writer lets it wait for the pictures.
        let movie = try await folder.movie(seconds: 40, rate: 10)
        for part in [0, 0.05, 0.3, 0.6] {
            let file = folder.url.appending(path: "canceled-\(part).mp4"), running = Mutex<Task<Void, any Error>?>(nil)
            let task = Task {
                try await MovieExporter.export(movie, MovieJob(speed: 1.5), to: file) { done in
                    if done > part { running.withLock { $0?.cancel() } }
                }
            }
            running.withLock { $0 = task }
            if part == 0 { task.cancel() }
            await #expect(throws: (any Error).self) { try await task.value }
            #expect(!FileManager.default.fileExists(atPath: file.path))
        }
    }

    /// Whoever comes after everything has been given up must not wait either.
    @Test func nobodyWaitsForAWriterThatIsGone() async throws {
        let writer = try AVAssetWriter(outputURL: folder.url.appending(path: "gone.mp4"), fileType: .mp4)
        let format = VideoFormat(width: 320, height: 200, framesPerSecond: 30, codec: .h264)
        let entrance = WriterEntrance(writer, pictures: AVAssetWriterInput(mediaType: .video, outputSettings: format.settings))
        try writer.start()
        writer.startSession(atSourceTime: .zero)
        writer.cancelWriting()
        await #expect(throws: (any Error).self) {
            try await entrance.append(CVReadOnlyPixelBuffer(unsafeBuffer: picture(width: 320, height: 200, brightness: 90)), at: .zero)
        }
    }

    @Test func refusesNonsense() async throws {
        let movie = try await folder.movie(seconds: 1)
        for job in [MovieJob(start: 5), MovieJob(speed: 0), MovieJob(crop: CGRect(x: 900, y: 0, width: 10, height: 10)), MovieJob(speed: .nan)] {
            await #expect(throws: MovieError.badInput) { try await export(movie, job) }
        }
        let text = folder.url.appending(path: "no-movie.mp4")
        try Data("nothing".utf8).write(to: text)
        await #expect(throws: (any Error).self) { try await export(text, MovieJob()) }
    }
}

@Suite struct PicturePlanTests {
    private func plan(_ job: MovieJob, width: Int = 2560, height: Int = 1440, rate: Double = 60, seconds: Double = 60) throws -> VideoFormat {
        try PicturePlan(width: width, height: height, framesPerSecond: rate, bitRate: 0, seconds: seconds, hasSound: true, job).format
    }

    @Test func keepsTheSizeUnlessAskedToChangeIt() throws {
        let format = try plan(MovieJob())
        #expect(format.width == 2560 && format.height == 1440 && format.framesPerSecond == 60)
        #expect(try plan(MovieJob(width: 1281)).width == 1282 && plan(MovieJob(width: 9000)).width == 2560)
    }

    @Test func fitsIntoWhatEncodersCanDo() throws {
        let format = try plan(MovieJob(), width: 5120, height: 2880)
        #expect(format.width == 4096 && format.height == 2304)
        let tall = try plan(MovieJob(), width: 2880, height: 5120)
        #expect(tall.width == 2304 && tall.height == 4096)
        #expect(try plan(MovieJob(format: .hevc), width: 5120, height: 2880).width == 5120)
    }

    @Test func aSmallFileGetsSmallerPictures() throws {
        // 10 MB for a minute.
        let format = try plan(MovieJob(largestSize: 10_000_000))
        #expect(format.framesPerSecond == 30 && format.width < 2560 && (1_000_000...1_200_000).contains(format.bitRate))
        // 100 MB are more than enough for a second.
        #expect(try plan(MovieJob(largestSize: 100_000_000), seconds: 1).width == 2560)
        #expect(throws: MovieError.tooLarge) { try plan(MovieJob(largestSize: 100_000)) }
    }

    @Test func leavesOutPicturesThatComeTooFast() {
        var thinner = PictureThinner(framesPerSecond: 30)
        #expect((0..<120).filter { thinner.keeps(Double($0) / 120) }.count == 30)
        thinner = PictureThinner(framesPerSecond: 60)
        #expect((0..<60).allSatisfy { thinner.keeps(Double($0) / 60 + ($0.isMultiple(of: 2) ? 0.002 : 0)) })
    }

    @Test func picturesFollowTheBeat() {
        var ticks = PictureTicks(rate: 10)
        // Two pictures within one beat: the later one counts. Then one that stays for a second.
        #expect(ticks.next(at: 0) == nil && ticks.next(at: 0.12) == 200)
        #expect(ticks.next(at: 0.18) == nil && ticks.next(at: 1.2) == 1000)
        #expect(ticks.last(until: 1.5) == 300)
    }
}
