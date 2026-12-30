import ScreenshotKit
import SwiftUI

/// Looks like a menu, but there may be hundreds of models in it.
struct ModelPicker: View {
    let setup: ModelSetup
    @State private var isOpen = false

    var body: some View {
        LabeledContent(L("translation.model")) {
            Button { isOpen = true } label: {
                HStack(spacing: 5) {
                    Text(setup.choice.isNone ? L("translation.model.none") : setup.choice.name).lineLimit(1).truncationMode(.middle)
                    Image(systemName: "chevron.up.chevron.down").font(.caption2.weight(.semibold)).foregroundStyle(.secondary)
                }
            }
            .frame(maxWidth: 300, alignment: .trailing)
            .accessibilityLabel(L("translation.model"))
            .accessibilityValue(setup.choice.isNone ? L("translation.model.none") : setup.choice.name)
            .popover(isPresented: $isOpen, arrowEdge: .bottom) { ModelBrowser(setup: setup) { isOpen = false } }
        }
    }
}

/// All models of a service, to look through or to search. A name that is not among them can be used as well.
struct ModelBrowser: View {
    static let width: CGFloat = 340
    /// So many are shown without having to scroll.
    private static let few = 8
    private static let tallest: CGFloat = 330

    let setup: ModelSetup
    let close: () -> Void
    @State private var search = ""
    /// The one that the return key chooses.
    @State private var marked: String?
    @FocusState private var isSearching: Bool

    init(setup: ModelSetup, close: @escaping () -> Void) {
        self.setup = setup
        self.close = close
        _marked = State(initialValue: setup.choice.isNone ? nil : setup.choice.id)
    }

    var body: some View {
        let found = Self.found(search, in: setup.models), other = Self.other(search, in: setup.models)
        // All as high as the highest, or the list would not know where the one is that it is to show.
        let height: CGFloat = setup.models.contains { $0.name != $0.id } ? 38 : 26
        VStack(spacing: 0) {
            SearchField(text: $search, prompt: setup.models.isEmpty ? L("translation.model.prompt") : L("translation.model.search"))
                .focused($isSearching)
                .padding(8)
            Divider()
            ScrollViewReader { scroller in
                ScrollView {
                    LazyVStack(spacing: 1) {
                        ForEach(found) { model in
                            ModelRow(model: model, isChosen: model.id == setup.choice.id, isMarked: model.id == marked) { choose(model) }
                                .frame(height: height)
                                .id(model.id)
                        }
                        if let other {
                            OtherRow(name: other, isMarked: marked == other) { choose(named: other) }
                                .frame(height: height)
                                .id(other)
                        }
                    }
                    .padding(.horizontal, 6)
                }
                .contentMargins(.vertical, 6, for: .scrollContent)
                .frame(maxHeight: Self.tallest)
                .fixedSize(horizontal: false, vertical: found.count <= Self.few)
                .onChange(of: marked) {
                    guard let marked else { return }
                    scroller.scrollTo(marked)
                    // The field keeps the focus, so nobody would say which one it is.
                    Announcement.say(found.first { $0.id == marked }?.name ?? L("translation.model.use", marked))
                }
                // Before it has a size, it would not know where its middle is.
                .onGeometryChange(for: Bool.self) { $0.size.height > 0 } action: { isLaidOut in
                    if isLaidOut, !setup.choice.isNone { scroller.scrollTo(setup.choice.id, anchor: .center) }
                }
            }
            Divider()
            footer
        }
        .frame(width: Self.width)
        .onAppear { isSearching = true }
        .onChange(of: search) { marked = (Self.found(search, in: setup.models).first?.id) ?? Self.other(search, in: setup.models) }
        .onKeyPress(.downArrow) { mark(1, among: found.map(\.id) + [other].compactMap(\.self)) }
        .onKeyPress(.upArrow) { mark(-1, among: found.map(\.id) + [other].compactMap(\.self)) }
        .onKeyPress(.return) {
            if let model = found.first(where: { $0.id == marked }) { choose(model) } else if let other { choose(named: other) }
            return .handled
        }
        .focusable()
        .focusEffectDisabled()
    }

    private var footer: some View {
        HStack(spacing: 6) {
            Text(L("translation.model.count", setup.models.count)).foregroundStyle(.secondary)
            Spacer()
            if setup.state == .busy { ProgressView().controlSize(.mini) }
            Button(L("translation.model.refresh")) { setup.refresh() }.buttonStyle(.link).disabled(setup.state == .busy)
        }
        .font(.callout)
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
    }

    private func mark(_ step: Int, among names: [String]) -> KeyPress.Result {
        guard !names.isEmpty else { return .ignored }
        let place = names.firstIndex { $0 == marked }.map { $0 + step } ?? 0
        marked = names[min(max(place, 0), names.count - 1)]
        return .handled
    }

    private func choose(_ model: ModelChoice) {
        setup.choose(model)
        close()
    }

    private func choose(named name: String) {
        setup.choose(named: name)
        close()
    }

    /// The models that have every word in their name. Neither capitals nor hyphens and dots matter.
    static func found(_ search: String, in models: [ModelChoice]) -> [ModelChoice] {
        let words = search.split(whereSeparator: \.isWhitespace).map(plain).filter { !$0.isEmpty }
        guard !words.isEmpty else { return models }
        return models.filter { model in words.allSatisfy(plain(model.id + model.name).contains) }
    }

    /// What the user has typed, if it could be the name of another model.
    static func other(_ search: String, in models: [ModelChoice]) -> String? {
        let name = search.trimmingCharacters(in: .whitespacesAndNewlines)
        return name.isEmpty || name.contains(where: \.isWhitespace) || models.contains { $0.id == name } ? nil : name
    }

    private static func plain(_ text: some StringProtocol) -> String { text.lowercased().filter { $0.isLetter || $0.isNumber } }
}

private struct SearchField: View {
    @Binding var text: String
    let prompt: String

    var body: some View {
        HStack(spacing: 6) {
            Image(systemName: "magnifyingglass").foregroundStyle(.secondary).accessibilityHidden(true)
            TextField(prompt, text: $text, prompt: Text(prompt)).textFieldStyle(.plain).labelsHidden().autocorrectionDisabled()
            if !text.isEmpty {
                Button { text = "" } label: { Image(systemName: "xmark.circle.fill") }
                    .buttonStyle(.plain)
                    .foregroundStyle(.secondary)
                    .help(L("translation.model.clear"))
                    .accessibilityLabel(L("translation.model.clear"))
            }
        }
        .padding(.horizontal, 8)
        .frame(height: 28)
        .background(.quaternary.opacity(0.6), in: .rect(cornerRadius: 7))
    }
}

/// A model with what it can do.
private struct ModelRow: View {
    let model: ModelChoice
    let isChosen: Bool
    let isMarked: Bool
    let choose: () -> Void

    var body: some View {
        BrowserRow(isMarked: isMarked, choose: choose) {
            Image(systemName: "checkmark").font(.caption.weight(.bold)).opacity(isChosen ? 1 : 0).frame(width: 12).accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 1) {
                Text(verbatim: model.name).lineLimit(1).truncationMode(.middle)
                if model.name != model.id { Text(verbatim: model.id).font(.caption).foregroundStyle(.secondary).lineLimit(1).truncationMode(.middle) }
            }
            Spacer(minLength: 8)
            if model.traits.sees == true { Ability(symbol: "eye", name: L("translation.model.sees")) }
            if model.traits.efforts?.isEmpty == false { Ability(symbol: "brain", name: L("translation.model.thinks")) }
        }
        .accessibilityAddTraits(isChosen ? .isSelected : [])
    }
}

private struct Ability: View {
    let symbol: String
    let name: String

    var body: some View {
        Image(systemName: symbol).font(.caption).foregroundStyle(.secondary).frame(width: 16).help(name).accessibilityLabel(name)
    }
}

/// A name that the service has not told.
private struct OtherRow: View {
    let name: String
    let isMarked: Bool
    let choose: () -> Void

    var body: some View {
        BrowserRow(isMarked: isMarked, choose: choose) {
            Image(systemName: "arrow.turn.down.right").font(.caption).foregroundStyle(.secondary).frame(width: 12).accessibilityHidden(true)
            Text(L("translation.model.use", name)).lineLimit(1).truncationMode(.middle)
            Spacer(minLength: 0)
        }
    }
}

private struct BrowserRow<Content: View>: View {
    let isMarked: Bool
    let choose: () -> Void
    @ViewBuilder let content: Content
    @State private var isUnderPointer = false
    @Environment(\.colorSchemeContrast) private var contrast

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 6)
        Button(action: choose) {
            HStack(spacing: 7) { content }
                .padding(.horizontal, 7)
                .frame(maxHeight: .infinity)
                .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .background(.quaternary.opacity(isMarked ? 1 : isUnderPointer ? 0.5 : 0), in: shape)
        .overlay { if isMarked, contrast == .increased { shape.strokeBorder(.tint, lineWidth: 2) } }
        .onHover { isUnderPointer = $0 }
    }
}
