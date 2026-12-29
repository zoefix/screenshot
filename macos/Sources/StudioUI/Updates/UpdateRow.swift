import ScreenshotKit
import SwiftUI

/// The state of updates in one row of the settings, with the button that fits it.
struct UpdateRow: View {
    @Environment(Studio.self) private var studio

    var body: some View {
        let updates = studio.updates, phase = updates.phase
        LabeledContent {
            if case .available = phase {
                Button(L("studio.updates.show")) { studio.show(.update) }.buttonStyle(.borderedProminent)
            } else {
                Button(L("studio.updates.check")) { updates.check() }.disabled(phase.isBusy)
            }
        } label: {
            HStack(spacing: 10) {
                UpdateSymbol(phase: phase)
                    .font(.title2)
                    .controlSize(.small)
                    .frame(width: 26, height: 26)
                VStack(alignment: .leading, spacing: 2) {
                    Text(updates.headline)
                    Text(updates.explanation ?? lastCheck)
                        .font(.callout)
                        .foregroundStyle(.secondary)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
            .accessibilityElement(children: .combine)
        }
        .glides(with: phase.stage)
    }

    private var lastCheck: String {
        guard let date = studio.updates.lastCheck else { return L("studio.updates.never") }
        let style = Date.RelativeFormatStyle(presentation: .named, locale: Locale(identifier: Localization.current))
        return L("studio.updates.lastCheck", date.formatted(style))
    }
}

/// A sign for the state of updates.
struct UpdateSymbol: View {
    let phase: UpdatePhase

    var body: some View {
        switch phase {
        case .checking, .downloading, .verifying, .installing, .relaunching:
            ProgressView().accessibilityHidden(true)
        case .idle: symbol("arrow.triangle.2.circlepath", .secondary)
        case .upToDate: symbol("checkmark.circle.fill", .green)
        case .available: symbol("arrow.down.circle.fill", .accentColor)
        case .failed: symbol("exclamationmark.triangle.fill", .orange)
        }
    }

    private func symbol(_ name: String, _ color: Color) -> some View {
        Image(systemName: name)
            .symbolRenderingMode(.hierarchical)
            .foregroundStyle(color)
            .accessibilityHidden(true)
    }
}

extension UpdateModel {
    /// The state in a few words.
    var headline: String {
        switch phase {
        case .idle: L("studio.updates.current", currentVersion)
        case .checking: L("studio.updates.checking")
        case .upToDate: L("studio.updates.latest")
        case .available(let release): L("studio.updates.offer", release.version)
        case .downloading, .verifying, .installing, .relaunching: L("studio.updates.installing")
        case .failed(_, _, .none): L("studio.updates.checkFailed")
        case .failed: L("studio.updates.installFailed")
        }
    }

    /// What went wrong, what it means and what to do.
    var explanation: String? {
        guard case .failed(let failure, _, _) = phase else { return nil }
        return L("update.failed.\(failure.rawValue)")
    }
}
