import Foundation
import Testing
@testable import ScreenshotKit

@Suite struct StylePresetsTests {
    private let temporary = TemporaryPreferences()
    private var preferences: Preferences { temporary.store }

    private func preset(_ name: String, style: OutputStyle = .backdrop) -> StylePreset {
        StylePreset(name: name, style: style, settings: StyleSettings(preferences))
    }

    @Test func aLookComesBackAsItWas() {
        let id = UUID().uuidString
        preferences[Key.followSystemCorners] = false
        preferences[Key.cornerRadius] = 24
        preferences[Key.shadow] = .soft
        preferences[Key.shadowRoom] = 12
        preferences[Key.backdrop] = .picture
        preferences[Key.backdropPicture] = id
        preferences[Key.backdropPadding] = 80
        preferences[Key.outputRatio] = .portrait
        preferences[Key.watermark] = "Aurora"
        preferences[Key.imageFormat] = .webp
        let kept = StylePresets([preset("Blog")])
        preferences[Key.stylePresets] = kept
        #expect(preferences[Key.stylePresets] == kept)

        let other = TemporaryPreferences()
        preferences[Key.stylePresets].all[0].settings.store(in: other.store)
        #expect(StyleSettings(other.store) == StyleSettings(preferences) && other.store[Key.backdropPicture] == id)
        #expect(OutputLook(preferences: other.store, style: .backdrop) == kept.all[0].look)
        #expect(other.store[Key.imageFormat] == .png, "the file is no part of a look")
    }

    @Test func leavesTheColorAndThePictureAloneThatItDoesNotNeed() {
        preferences[Key.backdropPicture] = "somebody's own"
        preferences[Key.backdropColor] = "#123456"
        let plain = preset("Dawn")
        #expect(plain.settings.picture == nil && plain.settings.color == nil)
        plain.settings.store(in: preferences)
        #expect(preferences[Key.backdropPicture] == "somebody's own" && preferences[Key.backdropColor] == "#123456")
        #expect(preferences.neededBackdropPictures == ["somebody's own"])
    }

    /// Until 1.0.1 nobody could choose how much room a shadow has.
    @Test(arguments: [(ShadowChoice.system, 56.0), (.soft, 14 * 2.8)]) func anOldPresetLooksTheWayItDid(shadow: ShadowChoice, room: Double) throws {
        preferences[Key.shadow] = shadow
        let text = try #require(StylePresets([preset("Clear", style: .transparent), preset("Blog")]).stored as? String)
        var entries = try #require(try JSONSerialization.jsonObject(with: Data(text.utf8)) as? [[String: Any]])
        for index in entries.indices {
            var settings = try #require(entries[index]["settings"] as? [String: Any])
            #expect(settings.removeValue(forKey: "shadowRoom") != nil)
            entries[index]["settings"] = settings
        }
        let presets = try #require(StylePresets.read(String(decoding: try JSONSerialization.data(withJSONObject: entries), as: UTF8.self)))
        let clear = try #require(presets["Clear"]), blog = try #require(presets["Blog"]), own = try #require(OutputLook.Shadow(shadow))
        #expect(clear.look == OutputLook(cornerRadius: 16, shadow: own, padding: .init(for: own)))

        blog.settings.store(in: preferences)
        #expect(preferences[Key.shadowRoom] == 28, "it says nothing about transparent images")
        clear.settings.store(in: preferences)
        #expect(preferences[Key.shadowRoom] == room && OutputLook(preferences: preferences, style: .transparent) == clear.look)
    }

    @Test func namesAreShortAndUnique() {
        var presets = StylePresets()
        var areKept = [presets.keep(preset("  My \n  blog "))]
        #expect(presets.all.map(\.name) == ["My blog"])
        areKept.append(presets.keep(preset("my BLOG", style: .plain)))
        #expect(presets.all.count == 1 && presets["MY blog"]?.style == .plain, "the new one takes the place of the old one")
        #expect(presets["My Blog"]?.name == "my BLOG")
        areKept.append(presets.keep(preset(String(repeating: "長", count: 99))))
        #expect(presets.all.last?.name.count == StylePresets.longestName)
        areKept.append(presets.keep(preset(" \n ")))
        #expect(areKept == [true, true, true, false] && presets.all.count == 2)
    }

    @Test func thereAreNotTooMany() {
        var presets = StylePresets((1...StylePresets.limit).map { preset("Style \($0)") })
        #expect(presets.isFull)
        // Each of them can still be changed.
        let areKept = [presets.keep(preset("One more")), presets.keep(preset("Style 3", style: .plain))]
        #expect(areKept == [false, true] && presets["Style 3"]?.style == .plain && presets["One more"] == nil)
        presets.remove("Style 3")
        #expect(!presets.isFull && presets.all.count == StylePresets.limit - 1 && presets["Style 3"] == nil)
    }

    @Test func whatIsBrokenIsLeftOut() throws {
        let text = try #require(StylePresets([preset("Blog"), preset("Chat")]).stored as? String)
        let entries = try #require(try JSONSerialization.jsonObject(with: Data(text.utf8)) as? [[String: Any]])
        var nameless = entries[0], strange = entries[0], colorless = entries[0], again = entries[0]
        var settings = try #require(entries[0]["settings"] as? [String: Any])
        nameless["name"] = " "
        strange["style"] = "sepia"
        settings["backdrop"] = "solid"
        settings["color"] = "red"
        colorless["name"] = "Red"
        colorless["settings"] = settings
        again["style"] = "plain"
        var mixed: [Any] = [5, "Blog", [String: Any](), nameless, strange, colorless]
        mixed += entries as [Any]
        mixed.append(again)
        let data = try JSONSerialization.data(withJSONObject: mixed)
        let presets = try #require(StylePresets.read(String(decoding: data, as: UTF8.self)))
        #expect(presets.all.map(\.name) == ["Blog", "Chat"] && presets.all[0].style == .backdrop)
        for nonsense in ["", "{}", "[", "null"] { #expect(StylePresets.read(nonsense) == nil) }
        #expect(StylePresets.read(5) == nil)
    }

    @Test func knowsWhichPicturesAreNeeded() {
        let ids = (0..<3).map { _ in UUID().uuidString }
        var presets = StylePresets()
        preferences[Key.backdrop] = .picture
        for (index, id) in ids.enumerated() {
            preferences[Key.backdropPicture] = id
            if index < 2 { presets.keep(preset("Style \(index)")) }
        }
        preferences[Key.stylePresets] = presets
        #expect(preferences.neededBackdropPictures == Set(ids))
        presets.remove("Style 0")
        preferences[Key.stylePresets] = presets
        #expect(preferences.neededBackdropPictures == Set(ids.dropFirst()))
    }
}
