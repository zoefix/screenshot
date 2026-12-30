import Foundation
import Testing
@testable import ScreenshotKit

/// Vanishes with the test.
private final class TemporaryCaptures: Sendable {
    let store = CaptureStore(root: FileManager.default.temporaryDirectory.appending(
        path: "screenshot-captures-" + UUID().uuidString, directoryHint: .isDirectory))

    deinit { try? FileManager.default.removeItem(at: store.root) }
}

@Suite struct CaptureStoreTests {
    private let captures = TemporaryCaptures()
    private var store: CaptureStore { captures.store }
    private let png = Data([0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A])

    private func entry(
        _ kind: CaptureEntry.Kind = .window, daysAgo: Double = 0, isTemporary: Bool = false
    ) -> CaptureEntry {
        CaptureEntry(
            date: Date(timeIntervalSinceNow: -86_400 * daysAgo), kind: kind, appName: "Safari", width: 1280,
            height: 720, scale: 2, style: .transparent, isTemporary: isTemporary)
    }

    @Test func everythingComesBack() throws {
        var entry = CaptureEntry(
            date: Date(timeIntervalSince1970: 1_798_554_036.25), kind: .window, appName: "Safari",
            apps: ["com.apple.Safari", "com.apple.Notes"], width: 1280, height: 720, scale: 1.5, isShaped: true, style: .backdrop, text: "Grüße, 世界")
        try store.add(entry, image: Data([1, 2, 3]), marks: "{\"marks\":[]}", preview: png)
        entry.hasMarks = true
        #expect(store.entry(entry.id) == entry)
        #expect(store.entries() == [entry] && store.recent(5) == [entry])
        #expect(try Data(contentsOf: store.image(of: entry.id)) == Data([1, 2, 3]))
        #expect(store.marks(of: entry.id) == "{\"marks\":[]}")
        let preview = try #require(store.preview(of: entry.id))
        #expect(try Data(contentsOf: preview) == png)
        #expect(store.size > 11)
    }

    @Test func everyKindAndStyleHasAName() throws {
        for kind in CaptureEntry.Kind.allCases {
            for style in OutputStyle.allCases {
                var entry = entry(kind)
                entry.style = style
                try store.add(entry, image: Data(), marks: nil, preview: nil)
                let kept = try #require(store.entry(entry.id)), drift = kept.date.timeIntervalSince(entry.date)
                #expect(kept.kind == kind && kept.style == style && abs(drift) < 0.001)
            }
        }
        #expect(store.entries().count == CaptureEntry.Kind.allCases.count * OutputStyle.allCases.count)
    }

    @Test func changesAreKept() throws {
        var entry = entry()
        try store.add(entry, image: Data([1]), marks: "old", preview: png)
        entry.style = .plain
        try store.addText("Hello", to: entry.id)
        try store.update(entry, marks: nil, preview: nil)
        let kept = try #require(store.entry(entry.id))
        #expect(kept.style == .plain && !kept.hasMarks && kept.text == "Hello")
        #expect(store.marks(of: entry.id) == nil && store.preview(of: entry.id) != nil)
    }

    @Test func badIdentifiersLeadNowhere() throws {
        let kept = entry()
        try store.add(kept, image: Data([1]), marks: nil, preview: nil)
        for id in ["", "..", "../\(kept.id)", kept.id + "/", UUID().uuidString] {
            #expect(store.entry(id) == nil && store.preview(of: id) == nil && store.marks(of: id) == nil)
            let image = store.image(of: id)
            #expect(image.deletingLastPathComponent().path == store.root.path)
            #expect(!FileManager.default.fileExists(atPath: image.path))
        }
        #expect(throws: (any Error).self) { try store.remove([kept.id, "../.."]) }
        #expect(store.entries().count == 1)
    }

    @Test func removesSomeOrAll() throws {
        let entries = (0..<4).map { entry(daysAgo: Double($0)) }
        for entry in entries { try store.add(entry, image: Data([1]), marks: nil, preview: nil) }
        #expect(store.entries().map(\.id) == entries.map(\.id))
        try store.remove([entries[1].id, UUID().uuidString])
        #expect(store.entries().map(\.id) == [entries[0].id, entries[2].id, entries[3].id])
        try store.removeAll()
        #expect(store.entries().isEmpty && store.size == 0)
    }

    @Test func oldOnesGo() throws {
        let entries = [entry(), entry(daysAgo: 8), entry(daysAgo: 31), entry(isTemporary: true)]
        for entry in entries { try store.add(entry, image: Data([1]), marks: nil, preview: nil) }
        #expect(store.recent(9).map(\.id) == entries.prefix(3).map(\.id))
        #expect(store.outdated(olderThanDays: 0, largerThanGigabytes: 0).isEmpty)
        // Nonsense in the preferences must not cost anybody a capture.
        #expect(store.outdated(olderThanDays: -5, largerThanGigabytes: -1).isEmpty)
        #expect(Set(store.outdated(olderThanDays: 7, largerThanGigabytes: 1)) == Set([entries[1].id, entries[2].id]))
        #expect(store.clean(olderThanDays: 30, largerThanGigabytes: 0) == 1)
        #expect(store.entries().count == 3)
    }

    @Test func leavesOutWhatOnlyANewerVersionKnows() throws {
        let known = entry(), unknown = entry(daysAgo: 40)
        for entry in [known, unknown] { try store.add(entry, image: Data([1]), marks: nil, preview: nil) }
        let file = store.image(of: unknown.id).deletingLastPathComponent().appending(path: "entry.json")
        let description = try String(contentsOf: file, encoding: .utf8).replacing("window", with: "hologram")
        try description.write(to: file, atomically: true, encoding: .utf8)
        #expect(store.entry(unknown.id) == nil && store.entries().map(\.id) == [known.id])
        // But it does not stay forever.
        #expect(store.clean(olderThanDays: 30, largerThanGigabytes: 0) == 1)
    }
}

@Suite struct ExcludedAppsTests {
    @Test func readsAndWritesLines() {
        var apps = ExcludedApps("com.example.one\n\n  com.example.two \r\ncom.example.ONE\n")
        #expect(apps.identifiers == ["com.example.one", "com.example.two"])
        apps.add("com.example.three")
        apps.add("com.example.two")
        apps.add(" ")
        #expect(apps.text == "com.example.one\ncom.example.two\ncom.example.three")
        apps.remove("COM.example.One")
        #expect(ExcludedApps(apps.text) == apps && apps.identifiers.count == 2)
    }

    @Test func knowsItsApps() {
        let apps = ExcludedApps("com.apple.Passwords")
        #expect(apps.contains("com.apple.Passwords") && apps.contains("com.apple.passwords"))
        #expect(!apps.contains("com.apple.Password") && !apps.contains(nil) && !ExcludedApps("").contains(""))
    }

    /// The system's own app for passwords has another part in the menu bar.
    @Test func knowsTheirPartsAsWell() {
        let apps = ExcludedApps("com.apple.Passwords\ncom.example.bank")
        for app in ["com.apple.Passwords", "com.apple.passwords.MenuBarExtra", "com.example.bank.a.b"] { #expect(apps.covers(app), "\(app)") }
        for app in ["com.apple.PasswordsAndMore", "com.example.banking", "com.example", "", nil] { #expect(!apps.covers(app), "\(app ?? "nil")") }
        #expect(!apps.contains("com.apple.Passwords.MenuBarExtra") && !ExcludedApps("").covers("com.example"))
    }
}
