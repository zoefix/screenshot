import CoreGraphics
import ScreenshotCore
import ScreenshotKit
import Testing
@testable import ReaderKit

@Suite struct SecretFinderTests {
    /// Not a real one, and in pieces, so that nobody takes it for a leak.
    private let key = ["sk", "abcdefghij0123456789"].joined(separator: "-")

    /// Letters are 15 pixels wide here, and an area reaches 4 pixels beyond its words.
    private func secrets(
        _ lines: MadeLine..., bounds: CGRect = CGRect(x: 0, y: 0, width: 2000, height: 1200)
    ) -> [FoundSecret] {
        let seen = lines.compactMap { $0.seen(in: bounds) }
        let blocks = arrangeLines(lines: seen.map { PlacedLine($0) }).blocks
        return SecretFinder.secrets(in: seen, blocks: blocks, scale: 2, bounds: bounds)
    }

    @Test func marksTheWordsAndNothingElse() {
        #expect(secrets(MadeLine("Write to anna@example.com today", x: 100, y: 100)) == [
            FoundSecret(kind: .email, areas: [CGRect(x: 231, y: 96, width: 248, height: 38)]),
        ])
        #expect(secrets(MadeLine("如果有問題請寫信到anna@example.com謝謝", x: 100, y: 100)) == [
            FoundSecret(kind: .email, areas: [CGRect(x: 366, y: 96, width: 248, height: 38)]),
        ])
        #expect(secrets(MadeLine("Version 27.2.1 of 2026-12-29", x: 100, y: 100)).isEmpty)
    }

    @Test func aValueMayBeBesideItsLabel() {
        let form = secrets(
            MadeLine("Name", x: 100, y: 100), MadeLine("Anna", x: 500, y: 100),
            MadeLine("Password", x: 100, y: 160), MadeLine("hunter2", x: 500, y: 160))
        #expect(form == [FoundSecret(kind: .key, areas: [CGRect(x: 496, y: 156, width: 113, height: 38)])])
        let phone = secrets(MadeLine("電話", x: 100, y: 100), MadeLine("23456789", x: 500, y: 100))
        #expect(phone.map(\.kind) == [.phone])
    }

    @Test func aNumberMayBeInFourBoxes() {
        let found = secrets(
            MadeLine("4111", x: 100, y: 100), MadeLine("1111", x: 300, y: 100), MadeLine("1111", x: 500, y: 100),
            MadeLine("1111", x: 700, y: 100))
        #expect(found.map(\.kind) == [.card])
        #expect(found.first?.areas.map(\.minX) == [96, 296, 496, 696])
    }

    @Test func aSecretMayGoOnInTheNextLine() {
        let broken = secrets(
            MadeLine("The key of the service is " + key, x: 100, y: 100),
            MadeLine("KLMNOPQRSTUVWXYZ and it is secret", x: 100, y: 138))
        #expect(broken == [FoundSecret(kind: .key, areas: [
            CGRect(x: 486, y: 96, width: 353, height: 38), CGRect(x: 96, y: 134, width: 248, height: 38),
        ])])
        let card = secrets(
            MadeLine("The number of my old credit card is 4111 1111", x: 100, y: 100),
            MadeLine("1111 1111 and it is not valid anymore", x: 100, y: 138))
        #expect(card == [FoundSecret(kind: .card, areas: [
            CGRect(x: 636, y: 96, width: 143, height: 38), CGRect(x: 96, y: 134, width: 143, height: 38),
        ])])
        let address = secrets(
            MadeLine("If there is a problem write to anna.long@exam", x: 100, y: 100),
            MadeLine("ple.com for more details", x: 100, y: 138))
        #expect(address.map(\.areas.count) == [2])
    }

    @Test func aCompleteAddressEndsWithItsLine() {
        let found = secrets(
            MadeLine("If there is a problem write to anna@example.com", x: 100, y: 100),
            MadeLine("for more details about it", x: 100, y: 138))
        #expect(found == [FoundSecret(kind: .email, areas: [CGRect(x: 561, y: 96, width: 248, height: 38)])])
    }

    @Test func areasStayInsideOfTheRegion() {
        let bounds = CGRect(x: 0, y: 0, width: 500, height: 32)
        let areas = secrets(MadeLine("key " + key, x: 2, y: 1), bounds: bounds).flatMap(\.areas)
        #expect(areas == [CGRect(x: 58, y: 0, width: 353, height: 32)])
    }

    @Test func aTranscriptLeadsBackToItsLines() {
        var transcript = Transcript()
        transcript.append("a😀b", line: 7, after: "\n")
        transcript.append("cd", line: 3, after: " ")
        #expect(transcript.text == "a😀b cd")
        #expect(transcript.parts(of: 3..<6) == [.init(line: 7, range: 3..<4), .init(line: 3, range: 0..<1)])
        #expect(transcript.parts(of: 4..<5).isEmpty)
    }
}
