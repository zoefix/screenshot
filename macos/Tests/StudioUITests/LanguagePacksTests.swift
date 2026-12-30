import Foundation
import ScreenshotKit
import Synchronization
import Testing
@testable import StudioUI

/// Plays the system, which has only the languages that it was told to have.
private nonisolated final class FakeLanguages: LanguagePackSource {
    private struct State {
        var installed: Set<String> = []
        var looks = 0
    }

    private let state = Mutex(State())

    /// How often somebody has asked.
    var looks: Int { state.withLock { $0.looks } }

    func install(_ tag: String) { state.withLock { _ = $0.installed.insert(tag) } }

    func packs(into target: String) async -> [LanguagePack] {
        let installed = state.withLock { state -> Set<String> in
            state.looks += 1
            return state.installed
        }
        return ["en", "ja", "zh-Hant"].filter { $0 != target }.map { LanguagePack(id: $0, state: installed.contains($0) ? .installed : .missing) }
    }
}

@Suite struct LanguagePacksTests {
    private let system = FakeLanguages()

    private func state(of tag: String, in packs: LanguagePacks) -> LanguagePack.State? { packs.packs?.first { $0.id == tag }?.state }

    /// The system only tells that its dialog is gone, and not whether anything is on its way.
    @Test func whoeverHasDeclinedCanTryAgain() async {
        let packs = LanguagePacks(source: system, pause: .milliseconds(5))
        await packs.load(into: "zh-Hant")
        packs.order("ja", into: "zh-Hant")
        #expect(packs.ordered == ["ja"])
        await packs.dialogClosed(for: "ja")
        #expect(packs.ordered.isEmpty && state(of: "ja", in: packs) == .missing)
        // Whoever has only sent it away gets the language all the same.
        system.install("ja")
        #expect(await eventually { state(of: "ja", in: packs) == .installed })
    }

    @Test func aDownloadDoesNotBringTheListOfAnotherLanguageBack() async {
        let packs = LanguagePacks(source: system, pause: .milliseconds(5))
        await packs.load(into: "zh-Hant")
        packs.order("ja", into: "zh-Hant")
        await packs.load(into: "en")
        let looks = system.looks
        #expect(await eventually { system.looks > looks + 6 })
        #expect(packs.packs?.map(\.id) == ["ja", "zh-Hant"])
        #expect(packs.ordered == ["ja"])
        system.install("ja")
        #expect(await eventually { packs.ordered.isEmpty })
        #expect(packs.packs?.map(\.id) == ["ja", "zh-Hant"])
        #expect(state(of: "ja", in: packs) == .installed)
    }
}
