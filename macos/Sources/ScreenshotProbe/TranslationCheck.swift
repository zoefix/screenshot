import CoreGraphics
import Foundation
import ScreenshotKit
import Synchronization
@testable import ReaderKit

/// Translates 60 pictures of which every text is known, and measures what people would notice (spec/TRANSLATION.md 12).
struct TranslationCheck {
    private let folder: URL
    /// Says which texts are wrong, and writes the pictures before and after.
    private let isLoud: Bool
    private let scenes: [TranslationScene]
    private let translator = SceneTranslator()

    /// `names` are those of the only scenes to look at. All of them count when there are none.
    init(folder: URL, isLoud: Bool, only names: [String] = []) {
        self.folder = folder
        self.isLoud = isLoud
        let named = TranslationScene.all.filter { names.contains($0.shortName) }
        scenes = named.isEmpty ? TranslationScene.all : named
    }

    /// Returns false when a limit was exceeded.
    func run() async throws -> Bool {
        if isLoud { try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true) }
        print("macOS", ProcessInfo.processInfo.operatingSystemVersionString)
        // The system gets its models ready for the first pictures of each kind. That says nothing about all others.
        for way in TranslationWay.allCases { _ = try await translate(.menu, way) }

        print(Self.row("", "", ["found", "left", "off by", "outside", "changed", "cut off", "first", "all", "memory"]))
        var total = SceneScore()
        for scene in scenes {
            var together = SceneScore()
            for way in TranslationWay.allCases {
                let (score, remarks) = try await translate(scene, way)
                print(Self.row(scene.name, way.name, Self.values(of: score)))
                if isLoud { for remark in remarks { print("    " + remark) } }
                together.add(score)
            }
            print(Self.row(scene.name, "together", Self.values(of: together)) + "\n")
            total.add(together)
        }
        print(Self.row("all scenes", "together", Self.values(of: total)))
        let missing = translator.missingLanguages
        if !missing.isEmpty { print("Not installed on this Mac, so a stand-in has translated from:", missing.joined(separator: ", ")) }
        return isGood(total)
    }

    /// The limits of the specification.
    private func isGood(_ total: SceneScore) -> Bool {
        let results = [
            check("lines found", String(format: "%.1f %%", total.share), "at least 98 %", total.share >= 98),
            check(
                "distance from the original", String(format: "%.1f pixels", total.distance), "at most \(Int(SceneScore.mostDistance)) pixels",
                total.distance <= SceneScore.mostDistance),
            check("translations outside of their place", "\(total.outside)", "none", total.outside == 0),
            check("changed pixels in what has to stay", "\(total.changed)", "none", total.changed == 0),
            check("first translations after", String(format: "%.2f seconds", total.first), "at most 1.5 seconds", total.first <= 1.5),
        ]
        return !results.contains(false)
    }

    private func check(_ name: String, _ value: String, _ limit: String, _ isFine: Bool) -> Bool {
        print("\(isFine ? "ok  " : "FAIL") \(name): \(value) (limit: \(limit))")
        return isFine
    }

    // MARK: One picture

    private func translate(_ scene: TranslationScene, _ way: TranslationWay) async throws -> (score: SceneScore, remarks: [String]) {
        let (picture, known, phrases) = try SceneCanvas.draw(scene, way, hasText: true), blank = try SceneCanvas.draw(scene, way, hasText: false).picture
        translator.expect(phrases)

        let events = SceneEvents(), clock = ContinuousClock(), start = clock.now
        let job = TranslateJob(
            region: CGRect(origin: .zero, size: picture.size), scale: Double(SceneCanvas.scale), target: way.target, second: way.target)
        let memory = Task.detached(priority: .high) { await Self.mostMemory() }
        defer { memory.cancel() }
        let outcome = try await PictureTranslator(words: translator).translate(picture, job: job) { events.note($0) }
        let end = clock.now
        memory.cancel()

        let result = events.result
        guard let page = result.page, let shown = SceneJudge.showing(Array(result.pieces.values), on: picture) else { throw ReaderError.failed }
        let judge = SceneJudge(
            known: known, target: way.target, page: page, pieces: result.pieces, picture: picture, shown: shown, blank: blank)
        let verdict = judge.judge(), problems = outcome.problem.map { ["problem: \($0)"] } ?? []
        var score = verdict.score
        score.first = ((result.first ?? end) - start) / .seconds(1)
        score.all = (end - start) / .seconds(1)
        score.memory = await memory.value
        if isLoud { try SceneCanvas.write(picture, shown, to: folder.appending(path: "\(scene.name) \(way.rawValue)".replacing(" ", with: "-") + ".png")) }
        return (score, problems + verdict.remarks)
    }

    /// Until its task is cancelled. The system itself only knows the most since the process began.
    private nonisolated static func mostMemory() async -> Double {
        var most = Footprint.megabytes
        while !Task.isCancelled {
            try? await Task.sleep(for: .milliseconds(4))
            most = max(most, Footprint.megabytes)
        }
        return most
    }

    // MARK: Output

    private static func values(of score: SceneScore) -> [String] {
        [
            String(format: "%.1f %%", score.share), "\(score.left)", String(format: "%.1f px", score.distance), "\(score.outside)",
            "\(score.changed) px", "\(score.cut)", String(format: "%.2f s", score.first), String(format: "%.2f s", score.all),
            String(format: "%.0f MB", score.memory),
        ]
    }

    private static func row(_ scene: String, _ way: String, _ values: [String]) -> String {
        func filled(_ text: String, _ width: Int) -> String { String(repeating: " ", count: max(width - text.count, 0)) }
        let names = scene + filled(scene, 22) + way + filled(way, 18)
        return names + values.map { filled($0, 10) + $0 }.joined()
    }
}

/// What a translation says while it goes on, and when it had something to show for the first time.
nonisolated final class SceneEvents: Sendable {
    nonisolated struct Result: Sendable {
        var page: TranslationPage?
        var pieces: [Int: SceneJudge.Piece] = [:]
        var first: ContinuousClock.Instant?
    }

    private let state = Mutex(Result())

    var result: Result { state.withLock { $0 } }

    func note(_ event: TranslationEvent) {
        let now = ContinuousClock.now
        state.withLock { result in
            switch event {
            case .page(let page):
                result.page = page
            case .lettered(let atlas, let blocks):
                result.first = result.first ?? now
                // Better words of the same block take the place of the ones before.
                for block in blocks { result.pieces[block.id] = (atlas, block) }
            case .refining:
                break
            }
        }
    }
}
