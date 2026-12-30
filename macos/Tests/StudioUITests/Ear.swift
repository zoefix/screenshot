import ScreenshotKit

/// Hears what VoiceOver would say.
final class Ear {
    private(set) var words: [String] = []

    func listen<Value>(_ work: () throws -> Value) rethrows -> Value {
        try Announcement.$listener.withValue({ [self] in words.append($0) }) { try work() }
    }

    /// Also hears what comes of it later, as long as this goes on.
    func listen<Value>(_ work: () async throws -> Value) async rethrows -> Value {
        try await Announcement.$listener.withValue({ [self] in words.append($0) }) { try await work() }
    }

    /// Everything since the last time.
    func empty() -> [String] {
        defer { words = [] }
        return words
    }
}
