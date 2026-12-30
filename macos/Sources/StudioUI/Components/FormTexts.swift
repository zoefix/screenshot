import SwiftUI

/// Something to know about the setting above it, right now.
struct Notice: View {
    let text: String

    init(_ text: String) { self.text = text }

    var body: some View {
        Label {
            Text(text).foregroundStyle(.secondary)
        } icon: {
            Image(systemName: "exclamationmark.triangle.fill").foregroundStyle(.orange).accessibilityHidden(true)
        }
        .font(.callout)
        .fixedSize(horizontal: false, vertical: true)
    }
}

/// An explanation below a section. Forms push the lines of a longer one to the right otherwise.
struct Footnote: View {
    let text: String

    init(_ text: String) { self.text = text }

    var body: some View {
        Text(text)
            .font(.callout)
            .foregroundStyle(.secondary)
            .multilineTextAlignment(.leading)
            .fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// A switch with a line that says what it does.
struct ExplainedToggle: View {
    let title: String
    let note: String
    @Binding var isOn: Bool

    init(_ title: String, note: String, isOn: Binding<Bool>) {
        self.title = title
        self.note = note
        _isOn = isOn
    }

    var body: some View {
        Toggle(isOn: $isOn) {
            Text(title)
            Text(note)
        }
    }
}

/// Shows or hides the rows below it. Each of them stays a row of its own, which those of a disclosure group do not.
struct DisclosureRow: View {
    let title: String
    @Binding var isOpen: Bool

    init(_ title: String, isOpen: Binding<Bool>) {
        self.title = title
        _isOpen = isOpen
    }

    var body: some View {
        Button { isOpen.toggle() } label: {
            HStack(spacing: 6) {
                Image(systemName: "chevron.right")
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(.secondary)
                    .rotationEffect(.degrees(isOpen ? 90 : 0))
                Text(title)
                Spacer(minLength: 0)
            }
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityRepresentation { DisclosureGroup(title, isExpanded: $isOpen) { EmptyView() } }
    }
}

extension View {
    /// A field to type into at the end of a row. The one that a form makes by itself does not look like one.
    func settingsField(width: CGFloat) -> some View {
        labelsHidden().textFieldStyle(.roundedBorder).multilineTextAlignment(.leading).autocorrectionDisabled().frame(maxWidth: width)
    }
}
