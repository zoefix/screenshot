import ScreenshotKit
import SwiftUI

/// The service of a model: where it is, the key for it, and which model translates.
struct ModelSection: View {
    @Bindable var setup: ModelSetup
    @Environment(Studio.self) private var studio

    var body: some View {
        let preferences = studio.preferences, isLocal = preferences[Key.translateEngine] == .local
        if let service = setup.service {
            Section {
                Picker(L("translation.service"), selection: preferences.binding(isLocal ? Key.localService : Key.cloudService)) {
                    ForEach(isLocal ? ModelService.local : ModelService.cloud, id: \.self) { Text($0.title).tag($0) }
                }
                if isLocal || service == .custom {
                    TextField(L("translation.address"), text: preferences.binding(Key.modelEndpoint(of: service)), prompt: Text(verbatim: "https://api.example.com/v1"))
                        .autocorrectionDisabled()
                        .onSubmit { setup.open() }
                }
                if setup.isConnected { ConnectedRows(setup: setup, service: service) } else { ConnectRow(setup: setup, service: service) }
                if case .failed(let problem) = setup.state { Notice(problem.text(service)) }
            } footer: {
                Footnote(isLocal ? L("translation.local.note", service.title) : L("translation.cloud.note", setup.access?.host ?? "…"))
            }
            .glides(with: setup.state)
            .glides(with: setup.isConnected)
            .task(id: service) { setup.open() }
            .alert(L("translation.consent.title", service.title), isPresented: isAsking, presenting: setup.asksAboutHost) { _ in
                Button(L("translation.consent.agree")) { setup.agree() }
                Button(L("action.cancel"), role: .cancel) { setup.asksAboutHost = nil }
            } message: { host in
                Text(L("translation.consent.note", host))
            }
        }
    }

    private var isAsking: Binding<Bool> { Binding { setup.asksAboutHost != nil } set: { if !$0 { setup.asksAboutHost = nil } } }
}

/// Before there is a connection.
private struct ConnectRow: View {
    @Bindable var setup: ModelSetup
    let service: ModelService

    var body: some View {
        LabeledContent {
            HStack(spacing: 8) {
                if !ModelService.local.contains(service) {
                    SecureField(L("translation.key"), text: $setup.key, prompt: Text(L("translation.key.prompt")))
                        .labelsHidden()
                        .textFieldStyle(.roundedBorder)
                        .frame(maxWidth: 260)
                        .onSubmit { setup.connect() }
                }
                Button(L("translation.connect")) { setup.connect() }
                    .disabled(setup.state == .busy || service.needsKey && setup.key.isEmpty)
                    .overlay(alignment: .center) { if setup.state == .busy { ProgressView().controlSize(.small) } }
            }
        } label: {
            Text(ModelService.local.contains(service) ? L("translation.connection") : L("translation.key"))
            if let page = service.keyPage { Link(L("translation.key.get"), destination: page).font(.callout) }
        }
    }
}

/// With a connection: the model, a test, and the way back.
private struct ConnectedRows: View {
    let setup: ModelSetup
    let service: ModelService
    @Environment(Studio.self) private var studio
    @State private var typesName = false
    @State private var name = ""

    var body: some View {
        let model = studio.preferences[Key.modelName(of: service)]
        if typesName || setup.models.isEmpty && setup.state != .busy {
            TextField(L("translation.model"), text: $name, prompt: Text(L("translation.model.prompt")))
                .autocorrectionDisabled()
                .onAppear { name = model }
                .onSubmit {
                    setup.choose(name)
                    typesName = false
                }
        } else {
            Picker(L("translation.model"), selection: choice(model)) {
                if model.isEmpty { Text(L("translation.model.none")).tag("") }
                if !model.isEmpty, !setup.models.contains(where: { $0.id == model }) { Text(verbatim: model).tag(model) }
                ForEach(setup.models) { Text(verbatim: $0.name).tag($0.id) }
                Divider()
                Text(L("translation.model.type")).tag(Self.typing)
            }
        }
        LabeledContent {
            HStack {
                Button(L("translation.test")) { setup.test() }.disabled(setup.state == .busy || model.isEmpty)
                Button(L("translation.disconnect")) { setup.disconnect() }
            }
        } label: {
            Text(L("translation.connection"))
            ConnectionState(state: setup.state, hasKey: setup.hasKey == true)
        }
    }

    /// Stands for the entry of the menu that opens the field. No model has a name like this.
    private static let typing = "\u{0}"

    private func choice(_ model: String) -> Binding<String> {
        Binding { model } set: { new in if new == Self.typing { typesName = true } else { setup.choose(new) } }
    }
}

private struct ConnectionState: View {
    let state: ModelSetup.State
    let hasKey: Bool

    var body: some View {
        switch state {
        case .busy: Text(L("translation.state.busy"))
        case .ready: Label { Text(L("translation.state.ready")) } icon: { Image(systemName: "checkmark.circle.fill").foregroundStyle(.green) }
        case .idle, .failed: Text(L(hasKey ? "translation.state.kept" : "translation.state.idle"))
        }
    }
}

extension ModelService {
    var title: String { name ?? L("translation.service.custom") }

    /// Where people get a key.
    fileprivate var keyPage: URL? {
        let page: String? = switch self {
        case .openAI: "https://platform.openai.com/api-keys"
        case .anthropic: "https://console.anthropic.com/settings/keys"
        case .gemini: "https://aistudio.google.com/apikey"
        case .deepSeek: "https://platform.deepseek.com/api_keys"
        case .qwen: "https://modelstudio.console.alibabacloud.com"
        case .custom, .ollama, .lmStudio: nil
        }
        return page.flatMap(URL.init(string:))
    }
}

extension ModelProblem {
    /// What has happened and what to do about it.
    func text(_ service: ModelService) -> String {
        switch self {
        case .badAddress: L("translation.problem.address")
        case .noKey: L("translation.problem.noKey")
        case .badKey: L("translation.problem.badKey")
        case .noCredit: L("translation.problem.noCredit")
        case .tooManyRequests: L("translation.problem.tooMany")
        case .unknownModel: L("translation.problem.unknownModel")
        case .overloaded: L("translation.problem.overloaded")
        case .tooLarge: L("translation.problem.tooLarge")
        case .refused: L("translation.problem.refused")
        case .noAnswer: L("translation.problem.noAnswer")
        case .unreachable: ModelService.local.contains(service) ? L("translation.problem.notRunning", service.title) : L("translation.problem.unreachable")
        // These only happen to assistants.
        case .missing, .signedOut, .tooOld, .strange: L("translation.problem.noAnswer")
        case .other(let status): L("translation.problem.other", status)
        }
    }
}
