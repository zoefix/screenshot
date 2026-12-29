import Foundation
import ScreenshotKit

/// Writes events, one JSON object per line. The reader may be gone: an update quits the app that started it.
struct EventPrinter: Sendable {
    private let output: FileHandle

    init(_ output: FileHandle = .standardOutput) {
        self.output = output
    }

    func callAsFunction(_ event: UpdateEvent) {
        guard var line = try? event.line() else { return }
        line.append(0x0A)
        try? output.write(contentsOf: line)
    }
}
