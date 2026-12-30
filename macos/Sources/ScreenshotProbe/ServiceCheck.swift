import CoreGraphics
import Foundation
import ScreenshotCore
import ScreenshotKit
@testable import ReaderKit

/// Translates made-up screens with a real model. Nothing else shows whether a service understands what it is asked, how long it takes
/// and how good its words are. The key is in the file that SCREENSHOT_KEY_FILE names. It goes nowhere but to the service.
struct ServiceCheck {
    private let folder: URL
    private let access: ModelAccess
    private let scenes: [TranslationScene]
    private let translator = SceneTranslator()

    /// `words` are a service and a model, and then in any order a protocol, an effort and scenes.
    init?(folder: URL, _ words: [String]) {
        guard words.count > 1, let service = ModelService(rawValue: words[0]) else { return nil }
        let more = words.dropFirst(2), region = service.regions[0]
        let line = more.compactMap(ModelProtocol.init(rawValue:)).first ?? service.protocols(in: region)[0]
        let file = ProcessInfo.processInfo.environment["SCREENSHOT_KEY_FILE"]
        let key = file.flatMap { try? String(contentsOfFile: $0, encoding: .utf8) }?.trimmingCharacters(in: .whitespacesAndNewlines)
        self.folder = folder
        access = ModelAccess(
            service, line, endpoint: service.endpoint(in: region, for: line), model: ModelChoice(id: words[1]),
            options: ModelOptions(effort: more.compactMap(ModelEffort.init(rawValue:)).first), key: key ?? "")
        let named = TranslationScene.all.filter { more.contains($0.shortName) }
        scenes = named.isEmpty ? [.menu] : named
    }

    func run() async throws -> Bool {
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        var access = access
        let known = await ModelCheck.of(ModelAccess(access.service, access.protocol, endpoint: access.endpoint, key: access.key))
        print(access.service.rawValue, access.protocol.rawValue, "models:", known.models.count, known.problem.map { "problem: \($0)" } ?? "")
        // Not everybody has a list, and not everything is on it.
        access.model = known.models.first { $0.id == access.model.id }
            ?? ModelChoice(id: access.model.id, traits: ModelTraits(translationTraits(way: access.way, body: Data())))
        let traits = access.model.traits
        print(access.model.name, "sees:", traits.sees as Any? ?? "?", "efforts:", traits.efforts.map { $0.map(\.rawValue) } as Any? ?? "?")

        let check = await ModelCheck.of(access)
        guard check.problem == nil, let found = check.traits else {
            print("problem:", check.problem as Any? ?? "?")
            return false
        }
        access.model.traits = found
        print("test:", Self.seconds(check.seconds ?? 0), "refused:", found.without.map(\.rawValue))
        var isGood = true
        for scene in scenes {
            for way in [TranslationWay.english, .japanese, .back] { isGood = try await translate(scene, way, access) && isGood }
        }
        return isGood
    }

    private func translate(_ scene: TranslationScene, _ way: TranslationWay, _ access: ModelAccess) async throws -> Bool {
        let (picture, _, phrases) = try SceneCanvas.draw(scene, way, hasText: true)
        translator.expect(phrases)
        var job = TranslateJob(
            region: CGRect(origin: .zero, size: picture.size), scale: Double(SceneCanvas.scale), target: way.target, second: way.target)
        job.model = access
        job.secrets = .cover
        let events = SceneEvents(), clock = ContinuousClock(), start = clock.now
        let outcome = try await PictureTranslator(words: translator).translate(picture, job: job) { events.note($0) }
        let end = clock.now, result = events.result, blocks = result.page?.blocks.filter { !$0.isKept } ?? []
        // Where it has the same words as this Mac, nobody notices that it has said something.
        let improved = blocks.count { result.pieces[$0.id]?.block.origin == .model }
        print("\n\(scene.name), \(way.name): \(improved) of \(blocks.count) texts by the model, first after", Self.seconds(((result.first ?? end) - start) / .seconds(1)),
              "all after", Self.seconds((end - start) / .seconds(1)), outcome.modelProblem.map { "problem: \($0)" } ?? "", "refused:", outcome.refused.map(\.rawValue))
        for block in blocks {
            let piece = result.pieces[block.id]?.block
            print("   ", piece?.origin.rawValue ?? "nobody", "|", block.text.replacing("\n", with: " "), "|", piece?.text.replacing("\n", with: " ") ?? "")
        }
        if let shown = SceneJudge.showing(Array(result.pieces.values), on: picture) {
            let name = [scene.shortName, way.rawValue, access.protocol.rawValue, access.options.effort?.rawValue ?? "auto"].joined(separator: "-")
            try SceneCanvas.write(picture, shown, to: folder.appending(path: name + ".png"))
        }
        return outcome.isRefined
    }

    private static func seconds(_ value: Double) -> String { String(format: "%.1f s", value) }
}
