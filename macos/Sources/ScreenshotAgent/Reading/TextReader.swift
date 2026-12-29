import AppKit
import Export
import ScreenshotKit

/// Reads what is in a selection. The text is on the clipboard at once; a panel shows it for a second look.
final class TextReader {
    private let preferences: Preferences
    private let client: any TextReading
    private let pasteboard: NSPasteboard
    private var panel: TextPanel?
    private var work: Task<Void, Never>?

    init(preferences: Preferences, client: any TextReading = ReaderClient(), pasteboard: NSPasteboard = .general) {
        self.preferences = preferences
        self.client = client
        self.pasteboard = pasteboard
    }

    /// `place` is where the image is on the desktop.
    func read(beside place: CGRect, _ load: @escaping @Sendable () async throws -> ImageContent) {
        close()
        let panel = TextPanel(beside: place)
        panel.onClose = { [weak self] in self?.close() }
        panel.onCopy = { [weak self] in self?.copy($0) }
        self.panel = panel
        panel.present()
        work = Task { [weak self, client] in
            let patience = Task {
                try await Task.sleep(for: .seconds(3))
                panel.show(.waiting)
            }
            defer { patience.cancel() }
            do {
                let content = try await load(), region = content.region
                let area = CGRect(x: region.x, y: region.y, width: region.width, height: region.height)
                let result = try await client.read(content.picture, job: ReadJob(region: area, scale: content.scale))
                guard !Task.isCancelled else { return }
                self?.finish(result, in: panel)
            } catch is CancellationError {
                return
            } catch CaptureError.noPermission {
                self?.close()
                StudioLink.show(.onboarding)
            } catch {
                Log.app.error("Reading failed: \(String(describing: error), privacy: .public)")
                if !Task.isCancelled { panel.show(.failed) }
            }
        }
    }

    func close() {
        work?.cancel()
        work = nil
        panel?.dismiss()
        panel = nil
    }

    private func finish(_ result: ReadResult, in panel: TextPanel) {
        let text = result.blocks.map(\.text).joined(separator: "\n")
        let copied = text.isEmpty ? result.codes.map(\.text).joined(separator: "\n") : text
        guard !copied.isEmpty else { return panel.show(.nothing) }
        copy(copied)
        panel.show(.found(text: text, codes: result.codes))
    }

    private func copy(_ text: String) {
        pasteboard.clearContents()
        pasteboard.setString(text, forType: .string)
    }
}

/// Finds text and codes. The app uses the reader service, checks bring their own results.
nonisolated protocol TextReading: Sendable {
    func read(_ bitmap: Bitmap, job: ReadJob) async throws -> ReadResult
}

nonisolated extension ReaderClient: TextReading {}
