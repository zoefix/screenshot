import ScreenshotCore
import ScreenshotKit
import SwiftUI

/// With a connection: the model, how it works, a test, and the way back.
struct ModelRows: View {
    let setup: ModelSetup
    let access: ModelAccess
    @State private var showsMore: Bool

    init(setup: ModelSetup, access: ModelAccess, showsMore: Bool = false) {
        self.setup = setup
        self.access = access
        self.showsMore = showsMore
    }

    var body: some View {
        let traits = access.model.traits
        Section {
            ModelPicker(setup: setup)
            if setup.lacksModels { Notice(wayToOne) }
            if !access.model.isNone {
                EffortRow(setup: setup)
                PictureRow(setup: setup, access: access)
                DisclosureRow(L("translation.advanced"), isOpen: $showsMore)
                if showsMore { AdvancedRows(setup: setup, access: access) }
            }
            ConnectionRow(setup: setup, hasModel: !access.model.isNone)
            if let refused = traits.refusedWords { Notice(L("translation.refused", refused)) }
        }
        .glides(with: access.model)
        .glides(with: showsMore)
        .glides(with: setup.lacksModels)
    }

    /// A program on this Mac tells about every model that it has. Others may have some that they do not list.
    private var wayToOne: String { access.service.isLocal ? L("translation.model.empty", access.service.title) : L("translation.model.unlisted") }
}

/// How long to think. Every model knows other levels.
private struct EffortRow: View {
    let setup: ModelSetup

    var body: some View {
        if setup.efforts.isEmpty {
            LabeledContent(L("translation.effort")) { Text(L("translation.effort.fixed")) }
        } else {
            Picker(selection: Binding { setup.effort } set: { setup.change(Key.modelEffort, to: $0, about: .effort) }) {
                Text(L("translation.effort.automatic")).tag(ModelEffort?.none)
                Divider()
                ForEach(setup.efforts, id: \.self) { Text(L("translation.effort.\($0.rawValue)")).tag(ModelEffort?.some($0)) }
            } label: {
                Text(L("translation.effort"))
                Text(L("translation.effort.note"))
            }
        }
    }
}

/// Whether the model gets to see what the texts are about.
private struct PictureRow: View {
    let setup: ModelSetup
    let access: ModelAccess

    var body: some View {
        let isBlind = access.model.traits.sees == false
        ExplainedToggle(
            L("translation.picture"), note: isBlind ? L("translation.picture.blind") : L("translation.picture.note"),
            isOn: Binding { access.options.sendsPicture && !isBlind } set: { setup.change(Key.modelSeesPicture, to: $0, about: .image) }
        )
        .disabled(isBlind)
    }
}

private struct ConnectionRow: View {
    let setup: ModelSetup
    let hasModel: Bool

    var body: some View {
        LabeledContent {
            HStack {
                Button(L("translation.test")) { setup.test() }.disabled(setup.state == .busy || !hasModel)
                Button(L("translation.disconnect")) { setup.disconnect() }
            }
        } label: {
            Text(L("translation.connection"))
            state
        }
    }

    @ViewBuilder private var state: some View {
        switch setup.state {
        case .busy: Text(L("translation.state.busy"))
        case .ready:
            let seconds = setup.seconds.map { $0.formatted(.number.precision(.fractionLength(1))) }
            Label {
                Text(seconds.map { L("translation.state.tested", $0) } ?? L("translation.state.ready"))
            } icon: {
                Image(systemName: "checkmark.circle.fill").foregroundStyle(.green).accessibilityHidden(true)
            }
        case .idle, .failed, .undeleted: Text(L(setup.hasKey == true ? "translation.state.kept" : "translation.state.idle"))
        }
    }
}

/// What hardly anybody has to change.
private struct AdvancedRows: View {
    let setup: ModelSetup
    let access: ModelAccess

    var body: some View {
        let service = access.service
        // Anthropic has done away with it.
        if service != .anthropic { TemperatureRow(setup: setup, value: access.options.temperature) }
        LimitRow(setup: setup, service: service, stored: access.options.limit).id(service)
        ExtrasRow(setup: setup, stored: access.options.extras).id(service)
        if !service.isLocal, service != .custom {
            AddressRow(
                setup: setup, title: L("translation.address.other"), service: service, usual: service.endpoint(in: setup.region, for: access.protocol))
        }
    }
}

private struct TemperatureRow: View {
    /// Where the slider begins. Most services call this usual.
    private static let usual = 1.0

    let setup: ModelSetup
    let value: Double?

    var body: some View {
        LabeledContent {
            HStack(spacing: 10) {
                if let value {
                    Slider(value: Binding { value } set: { change(($0 * 10).rounded() / 10) }, in: ModelOptions.temperatures) { Text(L("translation.temperature")) }
                        .labelsHidden()
                        .frame(width: 130)
                    Text(value.formatted(.number.precision(.fractionLength(1)))).monospacedDigit().foregroundStyle(.secondary)
                }
                Toggle(L("translation.automatic"), isOn: Binding { value == nil } set: { change($0 ? nil : Self.usual) }).toggleStyle(.checkbox)
            }
        } label: {
            Text(L("translation.temperature"))
            Text(L("translation.temperature.note"))
        }
        .glides(with: value == nil)
    }

    private func change(_ value: Double?) { setup.change(Key.modelTemperature, to: value, about: .temperature) }
}

private struct LimitRow: View {
    let setup: ModelSetup
    let service: ModelService
    let stored: Int?
    @State private var text = ""
    @FocusState private var isTyping: Bool

    var body: some View {
        LabeledContent {
            TextField(L("translation.limit"), text: $text, prompt: Text(L("translation.automatic")))
                .settingsField(width: 110)
                .focused($isTyping)
                .onSubmit(keep)
        } label: {
            Text(L("translation.limit"))
            Text(L("translation.limit.note"))
        }
        .onChange(of: text) { if limit == stored { setup.draft = nil } else { setup.draft = { keep() } } }
        .onChange(of: isTyping) { if !isTyping { keep() } }
        .onChange(of: stored, initial: true) { show(stored) }
    }

    /// Nothing leaves it to the app. Whoever types spaces or commas between the digits means the same number.
    private var limit: Int? {
        Int(text.filter(\.isNumber).prefix(9)).map { min(max($0, ModelOptions.limits.lowerBound), ModelOptions.limits.upperBound) }
    }

    private func show(_ limit: Int?) { text = limit?.formatted() ?? "" }

    private func keep() {
        setup.draft = nil
        let limit = limit
        show(limit)
        // Whoever chooses another service in the middle of a number leaves this field as well.
        if limit != stored, setup.service == service { setup.change(Key.modelLimit, to: limit, about: .limit) }
    }
}

/// For everything that the app knows nothing about. Only what can be added is kept.
private struct ExtrasRow: View {
    let setup: ModelSetup
    let stored: String
    @State private var text = ""

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            LabeledContent {} label: {
                Text(L("translation.extras"))
                Text(L("translation.extras.note"))
            }
            TextField(L("translation.extras"), text: $text, prompt: Text(verbatim: #"{ "service_tier": "flex" }"#), axis: .vertical)
                .labelsHidden()
                .textFieldStyle(.roundedBorder)
                .font(.callout.monospaced())
                .autocorrectionDisabled()
                .lineLimit(1...8)
            if let problem { Notice(problem) }
        }
        .onChange(of: stored, initial: true) { if problem == nil { text = stored } }
        .onChange(of: text) { if problem == nil, text != stored { setup.change(Key.modelExtras, to: text, about: .extras) } }
    }

    private var problem: String? {
        do {
            try checkTranslationExtras(text: text)
            return nil
        } catch TranslationExtrasError.Reserved(let name) {
            return L("translation.extras.reserved", name)
        } catch {
            return L("translation.extras.malformed")
        }
    }
}

private extension ModelTraits {
    /// What the user has asked for and the model does not accept, as a list for people. Whatever only the app knows about is not in
    /// it.
    var refusedWords: String? {
        let names = without.filter { [.image, .effort, .temperature, .limit, .extras].contains($0) }.map { L("translation.wish.\($0.rawValue)") }
        return names.isEmpty ? nil : names.formatted(.list(type: .and).locale(Localization.locale))
    }
}
