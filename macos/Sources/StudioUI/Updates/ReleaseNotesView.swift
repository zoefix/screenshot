import ScreenshotKit
import SwiftUI

/// What is new, in a card that scrolls.
struct ReleaseNotesView: View {
    let release: ReleaseInfo
    @Environment(\.colorSchemeContrast) private var contrast

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 12, style: .continuous)
        let blocks = ReleaseNotes.blocks(from: release.notes, in: Localization.current)
        ScrollView {
            VStack(alignment: .leading, spacing: 8) {
                if let title { Text(title).font(.headline).accessibilityAddTraits(.isHeader) }
                if blocks.isEmpty { Text(L("studio.updates.noNotes")).foregroundStyle(.secondary) }
                ForEach(Array(blocks.enumerated()), id: \.offset) { _, block in ReleaseNotesBlock(block: block) }
            }
            .textSelection(.enabled)
            .padding(14)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .scrollBounceBehavior(.basedOnSize)
        .background(.quinary, in: shape)
        .overlay { shape.strokeBorder(Color.primary.opacity(contrast == .increased ? 0.5 : 0.08)) }
        .clipShape(shape)
        .environment(\.openURL, OpenURLAction { ReleaseNotes.isSafe($0) ? .systemAction : .discarded })
    }

    /// Many releases are simply named after their version, which the window says already.
    private var title: String? {
        let title = release.title.trimmingCharacters(in: .whitespacesAndNewlines), version = release.version
        return ["", version, "v\(version)", "\(AppIdentity.name) \(version)"].contains(title) ? nil : title
    }
}

private struct ReleaseNotesBlock: View {
    let block: ReleaseNotes.Block

    var body: some View {
        switch block {
        case .heading(let level, let text):
            Text(ReleaseNotes.inline(text))
                .font(level <= 2 ? Font.headline : Font.subheadline.weight(.semibold))
                .padding(.top, 4)
                .accessibilityAddTraits(.isHeader)
        case .paragraph(let text):
            Text(ReleaseNotes.inline(text))
        case .item(let marker, let depth, let text):
            HStack(alignment: .firstTextBaseline, spacing: 6) {
                Text(marker)
                    .monospacedDigit()
                    .foregroundStyle(.secondary)
                    .frame(minWidth: 12, alignment: .trailing)
                Text(ReleaseNotes.inline(text))
            }
            .padding(.leading, CGFloat(depth) * 16)
            .accessibilityElement(children: .combine)
        case .code(let text):
            Text(text)
                .font(.system(.callout, design: .monospaced))
                .padding(8)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(.quaternary, in: .rect(cornerRadius: 6, style: .continuous))
        }
    }
}
