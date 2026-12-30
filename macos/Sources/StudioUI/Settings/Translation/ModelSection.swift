import ScreenshotKit
import SwiftUI

/// The service of a model: where it is, how to talk to it, and the key for it. Below that, the model and how it works.
struct ModelSection: View {
    @Bindable var setup: ModelSetup
    @Environment(Studio.self) private var studio

    var body: some View {
        let preferences = studio.preferences, isLocal = preferences[Key.translateEngine] == .local
        if let access = setup.access {
            let service = access.service
            Section {
                Picker(L("translation.service"), selection: preferences.binding(isLocal ? Key.localService : Key.cloudService)) {
                    ForEach(isLocal ? ModelService.local : ModelService.cloud, id: \.self) { Text($0.title).tag($0) }
                }
                WayRows(setup: setup, access: access)
                if !setup.isConnected { ConnectRow(setup: setup, access: access) }
                if case .failed(let problem) = setup.state { Notice(problem.text(service)) }
                if setup.state == .undeleted { Notice(L("translation.problem.undeleted")) }
            } footer: {
                Footnote(isLocal ? L("translation.local.note", service.title) : L(note(access), access.host ?? L("translation.address.above")))
            }
            .glides(with: setup.state)
            .glides(with: setup.isConnected)
            .glides(with: service)
            .task(id: ModelSetup.Place(access)) { setup.open() }
            .alert(L("translation.consent.title", service.title), isPresented: isAsking, presenting: setup.asksAboutHost) { _ in
                Button(L("translation.consent.agree")) { setup.agree() }
                Button(L("action.cancel"), role: .cancel) { setup.asksAboutHost = nil }
            } message: { host in
                Text(L("translation.consent.note", host))
            }
            if setup.isConnected { ModelRows(setup: setup, access: access) }
        }
    }

    /// What leaves this Mac.
    private func note(_ access: ModelAccess) -> String {
        access.options.sendsPicture && access.model.traits.maySee ? "translation.cloud.note" : "translation.cloud.note.text"
    }

    private var isAsking: Binding<Bool> { Binding { setup.asksAboutHost != nil } set: { if !$0 { setup.asksAboutHost = nil } } }
}

/// Where the service is, and the language that it is spoken to. Only what there is to choose.
private struct WayRows: View {
    let setup: ModelSetup
    let access: ModelAccess
    @Environment(Studio.self) private var studio

    var body: some View {
        let service = access.service, preferences = studio.preferences, protocols = service.protocols(in: setup.region)
        if service.regions.count > 1 {
            Picker(selection: Binding { setup.region } set: { preferences[Key.modelRegion(of: service)] = $0 }) {
                ForEach(service.regions, id: \.self) { Text(L("translation.region.\($0.rawValue)")).tag($0) }
            } label: {
                Text(L("translation.region"))
                Text(L("translation.region.note"))
            }
        }
        // Nobody knows the address of these but the user. Whoever has made a mistake in another one has to get back to it.
        let usual = service.endpoint(in: setup.region, for: access.protocol)
        if usual.isEmpty || service.isLocal || setup.hasOwnAddress && !setup.isConnected {
            AddressRow(setup: setup, title: L("translation.address"), service: service, usual: usual)
        }
        if protocols.count > 1 {
            Picker(selection: Binding { access.protocol } set: { preferences[Key.modelProtocol(of: service)] = $0 }) {
                ForEach(protocols, id: \.self) { Text(verbatim: $0.title).tag($0) }
            } label: {
                Text(L("translation.protocol"))
                Text(L(service == .custom ? "translation.protocol.note.custom" : "translation.protocol.note"))
            }
        }
    }
}

/// Another address than the usual one. It counts as soon as the user is done with it, not with every letter.
struct AddressRow: View {
    let setup: ModelSetup
    let title: String
    let service: ModelService
    let usual: String
    @Environment(Studio.self) private var studio
    @State private var address = ""
    @FocusState private var isTyping: Bool

    var body: some View {
        let stored = studio.preferences[Key.modelEndpoint(of: service)]
        LabeledContent(title) {
            TextField(title, text: $address, prompt: Text(verbatim: usual.isEmpty ? "https://api.example.com/v1" : usual))
                .settingsField(width: 300)
                .focused($isTyping)
                .onSubmit(keep)
        }
        .onChange(of: address) { if address == stored { setup.draft = nil } else { setup.draft = { keep() } } }
        .onChange(of: isTyping) { if !isTyping { keep() } }
        .onChange(of: stored, initial: true) { address = stored }
        .id(service)
    }

    private func keep() {
        setup.draft = nil
        studio.preferences[Key.modelEndpoint(of: service)] = address.trimmingCharacters(in: .whitespacesAndNewlines)
    }
}

/// Before there is a connection.
private struct ConnectRow: View {
    @Bindable var setup: ModelSetup
    let access: ModelAccess

    var body: some View {
        let service = access.service
        LabeledContent {
            HStack(spacing: 8) {
                if !service.isLocal {
                    SecureField(L("translation.key"), text: $setup.key, prompt: Text(L("translation.key.prompt")))
                        .settingsField(width: 260)
                        .onSubmit { setup.connect() }
                }
                Button(L("translation.connect")) { setup.connect() }
                    .disabled(!setup.canConnect)
                    .overlay(alignment: .center) { if setup.state == .busy { ProgressView().controlSize(.small) } }
            }
        } label: {
            Text(service.isLocal ? L("translation.connection") : L("translation.key"))
            if setup.hasKey == true, setup.state != .failed(.badKey) { Text(L("translation.state.kept")) }
            if let page = service.keyPage(in: setup.region) { Link(L("translation.key.get"), destination: page).font(.callout) }
        }
    }
}

extension ModelService {
    var title: String { name ?? L("translation.service.custom") }
}

extension ModelProtocol {
    /// Nobody translates these.
    var title: String {
        switch self {
        case .chat: "OpenAI Chat Completions"
        case .responses: "OpenAI Responses"
        case .messages: "Anthropic Messages"
        case .interactions: "Google Interactions"
        }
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
        case .unreachable: service.isLocal ? L("translation.problem.notRunning", service.title) : L("translation.problem.unreachable")
        // These only happen to assistants.
        case .missing, .signedOut, .tooOld, .strange: L("translation.problem.noAnswer")
        case .other(let status): L("translation.problem.other", status)
        }
    }
}
