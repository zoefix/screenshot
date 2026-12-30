import AppKit

/// Says something that can only be seen otherwise, for those who use VoiceOver. One thing is said once, by whoever knows about it first.
public enum Announcement {
    /// Gets everything instead of VoiceOver. For tests, which run side by side.
    @TaskLocal public static var listener: (@MainActor @Sendable (String) -> Void)? = nil

    /// Usually this is what the user has just asked for, and interrupts whatever is being read. What happens by itself `waits` for that.
    @MainActor
    public static func say(_ text: String, waits: Bool = false) {
        guard !text.isEmpty else { return }
        if let listener { return listener(text) }
        guard let app = NSApp else { return }
        let priority: NSAccessibilityPriorityLevel = waits ? .medium : .high
        NSAccessibility.post(
            element: app, notification: .announcementRequested, userInfo: [.announcement: text, .priority: priority.rawValue])
    }
}

/// For something that goes on changing, such as a size while an arrow key is held down: only what has come of it is said, once it rests.
@MainActor
public final class LateAnnouncement {
    private let rest: Duration
    private var waiting: Task<Void, Never>?

    public init(after rest: Duration = .milliseconds(450)) { self.rest = rest }

    /// Takes the place of whatever is still waiting. The text is asked for when it is time, and there may be none any more.
    public func say(_ text: @escaping @MainActor () -> String?) {
        waiting?.cancel()
        waiting = Task { [rest] in
            guard (try? await Task.sleep(for: rest)) != nil, let words = text() else { return }
            Announcement.say(words)
        }
    }

    public func cancel() {
        waiting?.cancel()
        waiting = nil
    }
}
