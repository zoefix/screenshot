import Foundation
import ScreenshotCore
import ScreenshotKit

/// The parts a file name can be put together from.
nonisolated enum FileNameToken: String, CaseIterable, Identifiable, Sendable {
    case date, time, app, width, height

    var id: Self { self }
    var text: String { "{\(rawValue)}" }
    var title: String { L("studio.token.\(rawValue)") }
}

/// How the name of a screenshot is put together. The preferences leave the default template empty.
nonisolated enum FileNameTemplate {
    private static let longest = 200

    static func shown(for stored: String, standard: String) -> String { stored.isEmpty ? standard : stored }

    static func stored(for typed: String, standard: String) -> String {
        let text = String(typed.trimmingCharacters(in: .whitespacesAndNewlines).prefix(longest))
        return text == standard ? "" : text
    }

    /// The name a screenshot taken at that moment would get, written the way the resident app writes it.
    static func example(_ template: String, at date: Date, format: ImageFormat) -> String {
        let parts = Calendar.current.dateComponents([.year, .month, .day, .hour, .minute, .second], from: date)
        let context = FileNameContext(
            date: String(format: "%04d-%02d-%02d", parts.year ?? 0, parts.month ?? 0, parts.day ?? 0),
            time: String(format: "%02d.%02d.%02d", parts.hour ?? 0, parts.minute ?? 0, parts.second ?? 0),
            app: "Safari", window: nil, width: 1280, height: 720, number: 1)
        return renderFileName(template: template, context: context) + "." + format.fileExtension
    }
}
