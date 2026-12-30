import ScreenshotKit
import SwiftUI

/// Which of the assistants on this Mac improves translations, and what it thinks with.
struct AssistantSection: View {
    @Bindable var setup: AssistantSetup

    var body: some View {
        let assistant = setup.assistant, report = setup.report
        Section {
            Picker(selection: Binding { assistant } set: { setup.choose($0) }) {
                ForEach(Assistant.allCases, id: \.self) { AssistantLabel(assistant: $0, report: setup.reports[$0], isLooking: setup.isLooking).tag($0) }
            } label: {
                Text(L("translation.assistant"))
                Text(L("translation.assistant.plan"))
            }
            .pickerStyle(.radioGroup)

            if let report, report.trouble == nil {
                // Without a usual one, only the choice of a model says who gets the texts.
                if setup.isAllowed || report.usual == nil { ModelChoiceRows(setup: setup, report: report) }
                if setup.isAllowed { StopRow(setup: setup) } else if setup.hasModel { UseRow(setup: setup) }
            }
            if let trouble = report?.trouble { Notice(L("translation.assistant.trouble.\(trouble.key)", assistant.name)) }
        } footer: {
            if let note { Footnote(note) }
        }
        .glides(with: assistant)
        .glides(with: report)
        .glides(with: setup.isAllowed)
        .glides(with: setup.hasModel)
        .onAppear { setup.open() }
        .onDisappear { setup.close() }
        .alert(L("translation.consent.title", assistant.name), isPresented: isAsking, presenting: setup.asksAbout) { _ in
            Button(L("translation.assistant.agree")) { setup.agree() }
            Button(L("action.cancel"), role: .cancel) { setup.asksAbout = nil }
        } message: { assistant in
            Text(L("translation.assistant.consent", assistant.name, setup.wanted?.server ?? assistant.company))
        }
    }

    private var isAsking: Binding<Bool> { Binding { setup.asksAbout != nil } set: { if !$0 { setup.asksAbout = nil } } }

    /// Who gets the texts. Nil as long as only the choice of a model will tell.
    private var note: String? {
        if let server = setup.chosen?.server { return L("translation.cloud.note", server) }
        if let report = setup.report, report.trouble == nil, !setup.hasModel { return nil }
        return L("translation.assistant.note", setup.assistant.company)
    }
}

/// The name of an assistant, and next to it whose it is, or why it cannot be used.
private struct AssistantLabel: View {
    let assistant: Assistant
    let report: AssistantReport?
    let isLooking: Bool

    var body: some View {
        HStack(spacing: 6) {
            Text(verbatim: assistant.name)
            if let report {
                Text(report.trouble.map { L("translation.assistant.state.\($0.key)") } ?? assistant.company).foregroundStyle(.secondary)
            } else if isLooking {
                ProgressView().controlSize(.mini)
            }
        }
        .accessibilityElement(children: .combine)
    }
}

/// Before the user has agreed.
private struct UseRow: View {
    let setup: AssistantSetup

    var body: some View {
        LabeledContent {
            Button(L("translation.assistant.use", setup.assistant.name)) { setup.use() }
        } label: {
            Text(L("translation.connection"))
            Text(L("translation.assistant.unused"))
        }
    }
}

/// What it thinks with.
private struct ModelChoiceRows: View {
    let setup: AssistantSetup
    let report: AssistantReport

    var body: some View {
        Picker(L("translation.model"), selection: Binding { setup.selected } set: { setup.choose(model: $0) }) {
            Text(usual).tag("")
            Divider()
            ForEach(report.models) { Text(verbatim: $0.title).tag($0.id) }
        }
        if !setup.hasModel { Notice(L("translation.assistant.choose", report.assistant.name)) }
        if !setup.efforts.isEmpty {
            Picker(selection: Binding { setup.effort } set: { setup.choose(effort: $0) }) {
                Text(L("translation.effort.automatic")).tag("")
                Divider()
                ForEach(setup.efforts, id: \.self) { Text(L("translation.effort.\($0)")).tag($0) }
            } label: {
                Text(L("translation.effort"))
                Text(L("translation.effort.note"))
            }
        }
    }

    /// What it uses as long as nobody has chosen, if it does.
    private var usual: String {
        guard report.usual != nil else { return L("translation.model.none") }
        return setup.usualModel.map { L("translation.assistant.automatic", $0) } ?? L("translation.assistant.automatic.plain")
    }
}

/// After the user has agreed.
private struct StopRow: View {
    let setup: AssistantSetup

    var body: some View {
        LabeledContent {
            Button(L("translation.assistant.stop")) { setup.stop() }
        } label: {
            Text(L("translation.connection"))
            if setup.hasModel {
                Label { Text(L("translation.state.ready")) } icon: {
                    Image(systemName: "checkmark.circle.fill").foregroundStyle(.green).accessibilityHidden(true)
                }
            } else {
                Text(L("translation.assistant.unused"))
            }
        }
    }
}

private extension AssistantReport.Model {
    /// With whose it is where there is more than one, and whether every word of it is billed.
    var title: String {
        let whose = [by, paid == true ? L("translation.assistant.billed") : nil].compactMap(\.self)
        return whose.isEmpty ? name : name + " – " + whose.joined(separator: ", ")
    }

    /// Who gets the texts if that is not simply the company of the assistant.
    var server: String? { paid == true ? by : nil }
}

private extension AssistantTrouble {
    /// Part of the keys of its texts. The rest is too seldom for texts of their own.
    var key: String {
        switch self {
        case .missing, .old, .strange, .rights, .login, .limit, .offline: rawValue
        case .slow, .busy, .model, .gone, .other: "other"
        }
    }
}
