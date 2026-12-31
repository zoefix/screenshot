import Foundation

/// A look under a name, to come back to it.
public struct StylePreset: Codable, Sendable, Equatable, Identifiable {
    public var name: String
    public var style: OutputStyle
    public var settings: StyleSettings

    public var id: String { name }
    public var look: OutputLook { OutputLook(settings, style: style) }

    public init(name: String, style: OutputStyle, settings: StyleSettings) {
        self.name = name
        self.style = style
        self.settings = settings
    }
}

/// The looks that the user has kept. Stored as JSON.
public struct StylePresets: Sendable, Equatable {
    public static let limit = 20
    /// In characters.
    public static let longestName = 30

    /// In the order they were added.
    public private(set) var all: [StylePreset] = []

    public init(_ presets: [StylePreset] = []) { presets.forEach { keep($0) } }

    public var isFull: Bool { all.count >= Self.limit }

    /// Like the system, this makes no difference between capital and small letters.
    public subscript(name: String) -> StylePreset? { index(of: name).map { all[$0] } }

    /// Adds a look, or changes the one with this name. False when it has no name or there is no room for it.
    @discardableResult
    public mutating func keep(_ preset: StylePreset) -> Bool {
        var preset = preset
        preset.name = Self.cleaned(preset.name)
        guard !preset.name.isEmpty else { return false }
        if let index = index(of: preset.name) {
            all[index] = preset
        } else {
            guard !isFull else { return false }
            all.append(preset)
        }
        return true
    }

    public mutating func remove(_ name: String) { all.removeAll { $0.name == name } }

    public static func cleaned(_ name: String) -> String {
        let words = name.split(whereSeparator: \.isWhitespace).joined(separator: " ")
        return String(words.prefix(longestName)).trimmingCharacters(in: .whitespaces)
    }

    private func index(of name: String) -> Int? {
        all.firstIndex { $0.name.caseInsensitiveCompare(name) == .orderedSame }
    }
}

extension StylePresets: PreferenceValue {
    /// What cannot be understood is left out, and the others stay.
    private struct Entry: Decodable {
        let preset: StylePreset?

        init(from decoder: any Decoder) throws {
            var preset = try? StylePreset(from: decoder)
            // Kept before there was a choice, and it has to look the same as then.
            if let old = preset, old.style == .transparent, old.settings.shadowRoom == nil {
                preset?.settings.shadowRoom = OutputLook.Shadow(old.settings.shadow)?.reach
            }
            self.preset = preset?.settings.isComplete == true ? preset : nil
        }
    }

    public static func read(_ object: Any) -> StylePresets? {
        guard let text = object as? String, text.utf8.count <= 1 << 20,
              let entries = try? JSONDecoder().decode([Entry].self, from: Data(text.utf8)) else { return nil }
        // Whichever of two has a name first has it.
        var presets = StylePresets()
        for preset in entries.compactMap(\.preset) where presets[StylePresets.cleaned(preset.name)] == nil { presets.keep(preset) }
        return presets
    }

    public var stored: Any? { (try? JSONEncoder().encode(all)).map { String(decoding: $0, as: UTF8.self) } }
}
