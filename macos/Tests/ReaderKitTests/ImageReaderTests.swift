import CoreGraphics
import CoreImage
import CoreImage.CIFilterBuiltins
import Foundation
import ScreenshotKit
import Testing
@testable import ReaderKit

/// Real text and a real code, read by the system. The first time a new program does this, the system gets its models
/// ready for it, which takes a while.
@Suite(.serialized, .timeLimit(.minutes(3))) struct ImageReaderTests {
    /// Whether the system can read here at all. On a real Mac it has to.
    private static let canRead = Task {
        guard Machine.isVirtual else { return true }
        guard let sample = Sample.picture(of: ["Screenshot"]) else { return false }
        return (try? await ImageReader.read(sample.surface, job: ReadJob(sample, findsText: true, findsCodes: true))) != nil
    }

    @Test(.enabled { await canRead.value }) func readsText() async throws {
        let page = try picture(width: 1200, height: 520) { context in
            try context.write("About pictures", x: 60, y: 420, size: 64)
            try context.write("Every picture stays on this Mac until you", x: 60, y: 320, size: 36)
            try context.write("decide to share it with somebody.", x: 60, y: 272, size: 36)
            try context.write("螢幕截圖會留在這台電腦上", x: 60, y: 170, size: 36)
            try context.write("Write to anna@example.com", x: 60, y: 70, size: 36)
        }
        let result = try await ImageReader.read(page.surface, job: ReadJob(page, findsText: true, findsWords: true, findsSecrets: true))
        #expect(result.blocks.map(\.text) == [
            "About pictures", "Every picture stays on this Mac until you decide to share it with somebody.",
            "螢幕截圖會留在這台電腦上", "Write to anna@example.com",
        ])
        #expect(result.blocks.map(\.lines.count) == [1, 2, 1, 1])
        let title = try #require(result.blocks.first?.area)
        #expect(title.contains(CGPoint(x: 100, y: 80)) && title.maxX > 400 && title.maxY < 130)

        #expect(result.text == result.blocks.map(\.text).joined(separator: "\n"))
        #expect(result.layout.contains("Mac until you\ndecide to share"))

        // The words in the picture lead to the same words in the text.
        let words = PictureText(result), about = try #require(words.areas(of: 0..<5).first)
        #expect(abs(about.minX - 60) < 20 && abs(about.maxX - 226) < 20)
        let start = try #require(words.place(closestTo: CGPoint(x: about.minX + 2, y: 80)))
        let end = try #require(words.place(closestTo: CGPoint(x: about.maxX - 2, y: 80)))
        #expect(words[start..<end] == "About")
        let dense = try #require(words.areas(of: result.text.utf16Range(of: "截圖")).first)
        #expect(dense.minX > 110 && dense.maxX < 225 && dense.midY > 300 && dense.midY < 370)

        #expect(result.secrets.map(\.kind) == [.email])
        let area = try #require(result.secrets.first?.areas.first)
        #expect(area.contains(CGPoint(x: 400, y: 438)))
        // The words in front of the address stay readable, and so does the line above it.
        #expect(area.minX > 150 && area.minY > 380 && area.maxX < 640 && area.maxY < 490)
    }

    /// The models of macOS leave out half of these, or take the Chinese in the middle of English for Latin letters.
    @Test(.enabled { await canRead.value }) func findsWhatTheModelsLose() async throws {
        let lines = ["會在使用者的電腦上重做可以自動化的部分", "他的意見是對的，你的也是", "把 Screenshot 拖到 Applications 的旁邊", "Open the 設定 window and press OK"]
        let page = try picture(width: 1000, height: 460) { context in
            for (index, line) in lines.enumerated() { try context.write(line, x: 50, y: CGFloat(370 - 100 * index), size: 30) }
        }
        let pictures = Pictures(of: try CheckedJob(ReadJob(page, findsText: true), of: page.surface)) {}
        // Also for somebody who does not read Chinese.
        for preferred in [["en-TW", "zh-Hant-TW"], ["en-US"]] {
            let found = try await LineFinder(languages: [], preferred: preferred).lines(in: pictures).sorted { $0.area.minY < $1.area.minY }
            #expect(found.map { $0.text.filter { !$0.isWhitespace } } == lines.map { $0.filter { !$0.isWhitespace } })
            // Every word has a place of its own, from the left to the right.
            for line in found {
                let words = line.words()
                for (word, next) in zip(words, words.dropFirst()) {
                    #expect(word.range.upperBound <= next.range.lowerBound && word.area.midX < next.area.midX)
                }
            }
        }
    }

    /// In large pictures Vision overlooks small text, often all of it at once.
    @Test(.enabled { await canRead.value }) func readsAScreenFullOfSmallText() async throws {
        let sentences = ["Every picture stays on this Mac until you share it.", "Drag it into another app, or copy it from there.", "The shortcuts of macOS come back when you quit."]
        let page = try picture(width: 2600, height: 1500) { context in
            for column in 0..<4 {
                for row in 0..<48 { try context.write(sentences[(row + column) % 3], x: CGFloat(20 + 640 * column), y: CGFloat(1464 - 30 * row), size: 20) }
            }
        }
        let result = try await ImageReader.read(page.surface, job: ReadJob(page, findsText: true)), lines = result.blocks.flatMap(\.lines)
        #expect(lines.count == 192)
        #expect(lines.count { sentences.contains($0.text) } > 185)
    }

    @Test(.enabled { await canRead.value }) func readsACodeThatNoTileHasSeenAsAWhole() async throws {
        let filter = CIFilter.qrCodeGenerator()
        filter.message = Data("https://example.com/?q=1".utf8)
        let pattern = try #require(filter.outputImage), renderer = CIContext(options: [.useSoftwareRenderer: true])
        let code = try #require(renderer.createCGImage(pattern, from: pattern.extent))
        // One tile ends at 2608 from the left, and the next one begins at 2512.
        let place = CGRect(x: 2250, y: 400, width: 620, height: 620)
        let page = try picture(width: 5120, height: 1400) { context in
            context.interpolationQuality = .none
            let bottom = 1400 - place.maxY
            context.draw(code, in: CGRect(x: place.minX, y: bottom, width: place.width, height: place.height))
        }
        let result = try await ImageReader.read(page.surface, job: ReadJob(page, findsCodes: true))
        #expect(result.codes.map(\.text) == ["https://example.com/?q=1"])
        let found = try #require(result.codes.first)
        #expect(found.isQR && found.area.width > 400)
        #expect(place.insetBy(dx: -10, dy: -10).contains(found.area))
        #expect(result.blocks.isEmpty && result.secrets.isEmpty)
    }

    /// In a small code like this one macOS 27 has seen the characters ロF and 口際. A translation of them would make it useless.
    @Test(.enabled { await canRead.value }) func aCodeIsNoText() async throws {
        let filter = CIFilter.qrCodeGenerator()
        filter.message = Data("https://example.com/?q=1".utf8)
        let pattern = try #require(filter.outputImage), renderer = CIContext(options: [.useSoftwareRenderer: true])
        let code = try #require(renderer.createCGImage(pattern, from: pattern.extent)), side = 4 * CGFloat(code.width)
        let page = try picture(width: 700, height: 460) { context in
            try context.write("Scan this code to sign in", x: 60, y: 400, size: 28)
            context.interpolationQuality = .none
            context.draw(code, in: CGRect(x: 60, y: 360 - side, width: side, height: side))
        }
        let pictures = Pictures(of: try CheckedJob(ReadJob(page, findsText: true), of: page.surface)) {}
        // A part of a larger region has no margin.
        let tile = Tile(area: CGRect(x: 0, y: 0, width: 700, height: 460), width: 700, height: 460, inset: .zero, zoom: 1)
        let seen = try await LineFinder(languages: ["zh-Hant", "en"]).page(of: tile, in: pictures.picture(of: tile))
        #expect(seen.codes.count == 1 && Page.joined([[seen]]).map(\.text) == ["Scan this code to sign in"])
    }

    /// What the system gets ready with.
    @Test(.enabled { await canRead.value }) func theSampleHasTextInBothScripts() async throws {
        let texts = Sample.texts(for: ["en-US", "zh-TW", "ja-JP"])
        #expect(texts.first == ["Screenshot", "螢幕截圖留在這台電腦"] && texts.count == 7 && Set(texts.dropFirst().flatMap(\.self)).count == 6)
        #expect(Sample.texts(for: ["en-US"]).first == ["Screenshot"] && Sample.texts(for: ["en-US"]).count == 8)
        let sample = try #require(Sample.picture(of: texts[0]))
        let result = try await ImageReader.read(sample.surface, job: ReadJob(sample, findsText: true))
        #expect(result.blocks.map(\.text) == texts[0])
        #expect(result.blocks.flatMap(\.lines).allSatisfy { $0.words.isEmpty })
        #expect(await ImageReader.prepare(step: texts.count), "there is nothing after the last one")
    }

    @Test func aCancelledRequestEnds() async throws {
        let page = try picture(width: 400, height: 200) { _ in }
        let reading = Task { () async throws -> ReadResult in
            while !Task.isCancelled { await Task.yield() }
            return try await ImageReader.read(page.surface, job: ReadJob(page, findsText: true))
        }
        reading.cancel()
        await #expect(throws: CancellationError.self) { try await reading.value }
    }
}
