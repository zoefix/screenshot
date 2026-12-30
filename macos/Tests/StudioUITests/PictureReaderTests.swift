import AppKit
import CoreGraphics
import Export
import Foundation
import ScreenshotCore
import ScreenshotKit
import Synchronization
import Testing
@testable import StudioUI

/// Says how large each picture was that it had to read.
nonisolated final class FakeReader: TextReading {
    private let text: String
    private let fails: Bool
    private let sizes = Mutex<[CGSize]>([])

    var seen: [CGSize] { sizes.withLock { $0 } }

    init(_ text: String, fails: Bool = false) {
        self.text = text
        self.fails = fails
    }

    func read(_ bitmap: Bitmap, job: ReadJob) async throws -> ReadResult {
        sizes.withLock { $0.append(job.region.size) }
        guard !fails else { throw ReadingError.service("gone") }
        guard !text.isEmpty else { return ReadResult() }
        let area = CGRect(x: 0, y: 0, width: 100, height: 20)
        let line = TextLine(text: text, area: area, confidence: 1, words: [TextWord(range: 0..<text.utf16.count, area: area)])
        return ReadResult(blocks: [TextBlock(lines: [line], text: text, area: area)], text: text)
    }
}

@Suite struct PictureReaderTests {
    private func picture() -> ImageContent {
        ImageContent(
            picture: solidPicture(200, 100, 0xFFFF_FFFF), region: PixelRect(x: 20, y: 10, width: 120, height: 60), scale: 2,
            origin: .zero, display: 1)
    }

    @Test func readsAPictureOnce() async {
        let fake = FakeReader("Hello"), reader = PictureReader(fake), picture = picture()
        async let first = reader.read { picture }
        async let second = reader.read { picture }
        let outcomes = await [first, second]
        #expect(outcomes == [.found, .found])
        #expect(await reader.read { picture } == .found && fake.seen == [CGSize(width: 120, height: 60)])
        #expect(reader.everything == "Hello" && reader.pixels == CGSize(width: 120, height: 60) && !reader.isReading)
    }

    @Test func saysThatThereIsNothing() async {
        let picture = picture()
        #expect(await PictureReader(FakeReader("")).read { picture } == .nothing)
        #expect(await PictureReader(FakeReader("a", fails: true)).read { picture } == .failed)
        #expect(await PictureReader(FakeReader("a")).read { throw ExportError.unreadable } == .failed)
    }

    @Test func anotherPictureStartsOver() async {
        let reader = PictureReader(FakeReader("Hello")), picture = picture()
        _ = await reader.read { picture }
        reader.isLit = true
        reader.reset()
        #expect(reader.content == nil && !reader.isLit && reader.everything == nil)
        #expect(await reader.read { picture } == .found)
    }

    // MARK: The program

    /// Something that says what a shell script prints.
    private func program(_ script: String, _ body: (ReaderProcess) async throws -> Void) async throws {
        let file = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString)
        try Data("#!/bin/sh\n\(script)\n".utf8).write(to: file)
        try FileManager.default.setAttributes([.posixPermissions: 0o700], ofItemAtPath: file.path)
        defer { try? FileManager.default.removeItem(at: file) }
        try await body(ReaderProcess(program: file))
    }

    private let job = ReadJob(region: CGRect(x: 20, y: 10, width: 120, height: 60), scale: 2)

    @Test(.timeLimit(.minutes(1))) func theProgramGetsThePixelsOfTheRegion() async throws {
        let script = """
            size=$(wc -c | tr -d ' ')
            printf '{"blocks":[],"text":"%s %s","layout":"","codes":[],"secrets":[]}' "$1" "$size"
            """
        try await program(script) { reader in
            let result = try await reader.read(picture().picture, job: job)
            #expect(result.text == "--read \(120 * 60 * 4)")
        }
    }

    @Test(.timeLimit(.minutes(1))) func aProgramThatFailsIsNoResult() async throws {
        let picture = picture().picture
        try await program("exit 3") { reader in
            await #expect(throws: ReadingError.self) { try await reader.read(picture, job: job) }
        }
        try await program("echo nonsense") { reader in
            await #expect(throws: ReadingError.self) { try await reader.read(picture, job: job) }
        }
        let missing = ReaderProcess(program: URL(filePath: "/nowhere/reader"))
        await #expect(throws: ReadingError.self) { try await missing.read(picture, job: job) }
        var outside = job
        outside.region = CGRect(x: 150, y: 0, width: 120, height: 60)
        await #expect(throws: ReadingError.self) { try await missing.read(picture, job: outside) }
    }

    @Test(.timeLimit(.minutes(1))) func nobodyWaitsForACancelledProgram() async throws {
        let picture = picture().picture, job = job
        try await program("exec sleep 50") { reader in
            let reading = Task { try await reader.read(picture, job: job) }
            try await Task.sleep(for: .milliseconds(300))
            reading.cancel()
            await #expect(throws: CancellationError.self) { try await reading.value }
        }
    }

    // MARK: Windows

    private func board() -> NSPasteboard { NSPasteboard(name: NSPasteboard.Name("screenshot-tests-" + UUID().uuidString)) }

    @Test func theHistoryCopiesText() async throws {
        let fake = FakeReader("Read"), board = board(), history = TemporaryHistory(reader: fake, pasteboard: board)
        defer { board.releaseGlobally() }
        let known = try history.add(daysAgo: 1, text: "Known"), new = try history.add(daysAgo: 2)
        // What was known before the image was covered must not get out.
        let covered = try history.add(daysAgo: 3, text: "Secret", marks: croppedAndCovered())
        let model = HistoryModel(history.studio)
        await model.take(.everything)
        model.select([known.id, new.id, covered.id])
        model.perform(.read)
        await model.finish()
        #expect(board.string(forType: .string) == "Known\n\nRead\n\nRead")
        #expect(fake.seen == [CGSize(width: 120, height: 80), CGSize(width: 60, height: 80)])
        #expect(model.notice != nil && model.failure == nil)
    }

    @Test func theLargePictureLightsUp() async throws {
        let board = board(), history = TemporaryHistory(reader: FakeReader("Read"), pasteboard: board)
        defer { board.releaseGlobally() }
        let entry = try history.add(), model = HistoryModel(history.studio)
        await model.take(.everything)
        model.select([entry.id])
        model.view()
        model.perform(.read)
        await model.finish()
        #expect(model.viewer.text.isLit && board.string(forType: .string) == "Read")
        model.perform(.read)
        #expect(!model.viewer.text.isLit && model.viewer.text.content != nil)
        model.endViewing()
        #expect(model.viewer.text.content == nil)
    }

    @Test func theEditorCopiesWhatCanBeSeen() async throws {
        let board = board(), history = TemporaryHistory(), fake = FakeReader("Seen")
        defer { board.releaseGlobally() }
        let entry = try history.add(marks: croppedAndCovered())
        let model = try #require(EditorModel(
            entry.id, store: history.store, preferences: history.preferences.store, reader: fake, pasteboard: board))
        var notices: [String] = []
        model.onText = { notices.append($0) }
        await model.load()
        model.toggleText()
        #expect(await eventually { board.string(forType: .string) == "Seen" })
        #expect(model.text.isLit && fake.seen == [CGSize(width: 60, height: 80)] && notices.count == 1)
        // Any change makes it a picture that nobody has read.
        model.rotate()
        #expect(model.text.content == nil && !model.text.isLit)
        model.toggleText()
        #expect(await eventually { model.text.content != nil })
        model.toggleText()
        #expect(model.text.content == nil)
    }
}
