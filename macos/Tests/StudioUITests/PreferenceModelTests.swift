import Observation
import ScreenshotKit
import Testing
@testable import StudioUI

@Suite struct PreferenceModelTests {
    private let temporary = TemporaryPreferences()

    @Test func startsWithTheDefaults() {
        #expect(temporary.model[Key.outputStyle] == .transparent)
        #expect(temporary.model[Key.thumbnailSeconds] == 6)
        #expect(temporary.model[Key.captureShortcut] == HotKey(keyCode: 18, modifiers: [.command, .shift]))
    }

    @Test func writesAtOnce() {
        temporary.model[Key.imageFormat] = .webp
        #expect(temporary.store[Key.imageFormat] == .webp)
    }

    @Test func bindingsReadAndWrite() {
        let binding = temporary.model.binding(Key.freezeScreen)
        #expect(binding.wrappedValue)
        binding.wrappedValue = false
        #expect(!temporary.store[Key.freezeScreen])
        temporary.store[Key.freezeScreen] = true
        #expect(binding.wrappedValue)
    }

    @Test func resettingBringsTheDefaultBack() {
        temporary.model[Key.cornerRadius] = 30
        temporary.model.reset(Key.cornerRadius)
        #expect(temporary.model[Key.cornerRadius] == 16)
    }

    @Test func aClearedShortcutIsNotTheDefault() {
        temporary.model[Key.captureShortcut] = nil
        #expect(temporary.model[Key.captureShortcut] == nil)
        temporary.model.reset(Key.captureShortcut)
        #expect(temporary.model[Key.captureShortcut] != nil)
    }

    @Test func viewsLearnOfAChange() async {
        await confirmation { changed in
            withObservationTracking { _ = temporary.model[Key.shadow] } onChange: { changed() }
            temporary.model[Key.shadow] = .soft
        }
    }

    @Test func theLookFollowsThePreferences() async {
        await confirmation { changed in
            withObservationTracking { _ = temporary.model.look } onChange: { changed() }
            temporary.model[Key.outputStyle] = .plain
        }
        #expect(temporary.model.look == OutputLook())
    }

    /// One of many that a preset sets. Views must not see the others later.
    @Test func aWholeLookChangesAtOnce() async {
        let other = TemporaryPreferences()
        other.store[Key.shadow] = .soft
        other.store[Key.backdrop] = .graphite
        other.store[Key.outputRatio] = .wide
        other.store[Key.watermark] = "Aurora"
        await confirmation { changed in
            withObservationTracking { _ = temporary.model.styleSettings } onChange: { changed() }
            temporary.model.styleSettings = other.model.styleSettings
        }
        #expect(temporary.model.styleSettings == other.model.styleSettings)
        #expect(temporary.model.look(for: .backdrop) == other.model.look(for: .backdrop) && temporary.store[Key.outputRatio] == .wide)
    }

    @Test func newPresetsHaveANameToBeginWith() {
        let settings = temporary.model.styleSettings
        var presets = StylePresets()
        for number in 1...StylePresets.limit {
            #expect(presets.freeName { "Style \($0)" } == "Style \(number)")
            presets.keep(StylePreset(name: "style \(number)", style: .plain, settings: settings))
        }
        presets.remove("style 7")
        #expect(presets.freeName { "Style \($0)" } == "Style 7")
    }

    @Test func followsAnotherProcess() async {
        let (changes, notice) = AsyncStream.makeStream(of: Void.self)
        withObservationTracking { _ = temporary.model[Key.screenPermission] } onChange: { notice.finish() }
        let patience = Task {
            try? await Task.sleep(for: .seconds(5))
            notice.yield()
            notice.finish()
        }
        // A second object stands in for the other process: both only meet in the database and its notifications.
        let other = Preferences(suite: temporary.suite)
        other[Key.screenPermission] = true
        var ranOutOfPatience = false
        for await _ in changes { ranOutOfPatience = true }
        patience.cancel()
        #expect(!ranOutOfPatience)
        #expect(temporary.model[Key.screenPermission])
    }
}
