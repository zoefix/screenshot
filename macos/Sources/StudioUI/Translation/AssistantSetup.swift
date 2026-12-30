import Foundation
import Observation
import ScreenshotKit

/// Finds out which assistants there are on this Mac, whether they can be used, and what they can think with.
nonisolated protocol AssistantLooking: Sendable {
    /// One report for each, as soon as it is known. They are asked nothing that would count towards a plan.
    func reports() -> AsyncStream<AssistantReport>
}

/// Has the program do it that asks them for translations, too.
nonisolated struct AssistantLook: AssistantLooking {
    var program = AppPaths.assistants

    func reports() -> AsyncStream<AssistantReport> {
        AsyncStream { continuation in
            let work = Task { [program] in
                defer { continuation.finish() }
                let input = Pipe(), output = Pipe(), process = Process()
                process.executableURL = program
                process.arguments = ["look"]
                process.standardInput = input
                process.standardOutput = output
                process.standardError = FileHandle.nullDevice
                process.qualityOfService = .userInitiated
                guard (try? process.run()) != nil else { return }
                // It stops when this end is closed.
                defer { try? input.fileHandleForWriting.close() }
                let inbox = LineInbox(output.fileHandleForReading)
                while let line = await inbox.next() {
                    if let report = try? JSONDecoder().decode(AssistantReport.self, from: line) { continuation.yield(report) }
                }
            }
            continuation.onTermination = { _ in work.cancel() }
        }
    }
}

/// What the user wants of the assistants: which one, with which model, and that it may see their captures.
@Observable
final class AssistantSetup {
    /// What is known so far.
    private(set) var reports: [Assistant: AssistantReport] = [:]
    private(set) var isLooking = false
    /// The user has to agree before anything may go to this one.
    var asksAbout: Assistant?

    @ObservationIgnored private let preferences: PreferenceModel
    @ObservationIgnored private let look: any AssistantLooking
    @ObservationIgnored private var work: Task<Void, Never>?

    init(preferences: PreferenceModel, look: any AssistantLooking) {
        self.preferences = preferences
        self.look = look
    }

    var assistant: Assistant { preferences[Key.assistant] }
    var report: AssistantReport? { reports[assistant] }

    /// The user has agreed that it gets captures.
    var isAllowed: Bool {
        _ = preferences[Key.modelConsent]
        return ModelConsent(preferences.store).includes(assistant.consent)
    }

    // MARK: Looking

    /// Something may have been installed since the last time, so this looks again each time the settings are opened.
    func open() {
        work?.cancel()
        isLooking = true
        work = Task { [look] in
            for await report in look.reports() { reports[report.assistant] = report }
            guard !Task.isCancelled else { return }
            // The program did not say anything about these.
            for assistant in Assistant.allCases where reports[assistant] == nil { reports[assistant] = AssistantReport(assistant, trouble: .other) }
            isLooking = false
        }
    }

    func close() {
        work?.cancel()
        isLooking = false
    }

    /// For tests, which have to know when it is over.
    func settle() async { await work?.value }

    // MARK: Choosing

    func choose(_ assistant: Assistant) {
        preferences[Key.assistant] = assistant
        asksAbout = nil
    }

    func use() { asksAbout = assistant }

    func agree() {
        guard let assistant = asksAbout else { return }
        asksAbout = nil
        ModelConsent(preferences.store).add(assistant.consent)
    }

    func stop() { ModelConsent(preferences.store).remove(assistant.consent) }

    /// Empty for the usual one.
    var model: String { preferences[Key.assistantModel(of: assistant)] }
    /// Empty for how hard the model thinks by itself.
    var effort: String { preferences[Key.assistantEffort(of: assistant)] }

    /// How hard the chosen model can think. Empty as long as none is chosen, or when there is nothing to choose.
    var efforts: [String] { report?.models.first { $0.id == model }?.efforts ?? [] }

    func choose(model: String) {
        preferences[Key.assistantModel(of: assistant)] = model
        if !efforts.contains(effort) { choose(effort: "") }
    }

    func choose(effort: String) { preferences[Key.assistantEffort(of: assistant)] = effort }

    /// What it uses as long as nobody has chosen.
    var usualModel: String? {
        guard let usual = report?.usual else { return nil }
        return report?.models.first { $0.id == usual.model }?.name ?? usual.model
    }
}
