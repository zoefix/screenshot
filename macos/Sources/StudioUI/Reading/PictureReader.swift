import CoreGraphics
import Export
import Observation
import ScreenshotKit

/// Finds the text of a picture that is on screen, so that it can be selected right there.
@Observable
final class PictureReader {
    enum Outcome { case found, nothing, failed }

    /// Nil until the picture was read.
    private(set) var content: PictureText?
    /// Of the picture that was read.
    private(set) var pixels = CGSize(width: 1, height: 1)
    private(set) var isReading = false
    /// Everything but the text is darkened, because the user has asked for it.
    var isLit = false

    @ObservationIgnored private let reader: any TextReading
    /// The number of the picture. What belongs to one before it comes too late.
    @ObservationIgnored private var turn = 0
    @ObservationIgnored private var work: Task<Outcome, Never>?

    init(_ reader: any TextReading) { self.reader = reader }

    /// Another picture, or the same one with changes.
    func reset() {
        turn += 1
        work?.cancel()
        work = nil
        if content != nil { content = nil }
        if isReading { isReading = false }
        if isLit { isLit = false }
    }

    /// Reads the picture unless that was done already or somebody else is about to.
    func read(_ load: @escaping @Sendable () async throws -> ImageContent) async -> Outcome {
        if let content { return content.isEmpty && content.codes.isEmpty ? .nothing : .found }
        if let work { return await work.value }
        let turn = turn, task = Task { [reader] in
            do {
                let picture = try await load(), region = picture.region
                let area = CGRect(x: region.x, y: region.y, width: region.width, height: region.height)
                let result = try await reader.read(picture.picture, job: ReadJob(region: area, scale: picture.scale, findsWords: true))
                guard turn == self.turn else { return Outcome.failed }
                pixels = area.size
                let text = PictureText(result)
                content = text
                return text.isEmpty && text.codes.isEmpty ? .nothing : .found
            } catch {
                if !(error is CancellationError) { Log.studio.error("Picture was not read: \(String(describing: error), privacy: .public)") }
                return .failed
            }
        }
        work = task
        isReading = true
        let outcome = await task.value
        guard turn == self.turn else { return outcome }
        work = nil
        isReading = false
        return outcome
    }

    /// Everything there is to copy: the text, or what the codes say when there is none.
    var everything: String? {
        guard let content else { return nil }
        return content.isEmpty ? content.codes.map(\.text).joined(separator: "\n") : content.text
    }
}
