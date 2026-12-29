import ScreenshotKit
import SwiftUI

/// The update window: what is new, and one button to get it.
struct UpdateView: View {
    static let size = CGSize(width: 460, height: 440)

    @Environment(Studio.self) private var studio

    var body: some View {
        let phase = studio.updates.phase
        VStack(alignment: .leading, spacing: 16) {
            header(phase)
            // On top of each other, so nothing moves while one state fades into the next.
            ZStack {
                if let release = phase.release {
                    ReleaseNotesView(release: release)
                } else {
                    UpdateSymbol(phase: phase).font(.system(size: 44)).controlSize(.regular)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            ZStack(alignment: .bottom) { UpdateActions(phase: phase) }
        }
        .padding(.horizontal, 20)
        .padding(.bottom, 20)
        .padding(.top, 4)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .glides(with: phase.stage)
        .task(id: phase.isRelaunching) {
            // The updater asks Studio to quit. Should that fail, the outdated Studio still has to go.
            guard phase.isRelaunching, (try? await Task.sleep(for: .seconds(5))) != nil else { return }
            NSApp.terminate(nil)
        }
    }

    private func header(_ phase: UpdatePhase) -> some View {
        HStack(spacing: 14) {
            AppIcon(size: 64)
            VStack(alignment: .leading, spacing: 3) {
                Text(title(phase))
                    .font(.title3.weight(.semibold))
                    .fixedSize(horizontal: false, vertical: true)
                    .accessibilityAddTraits(.isHeader)
                Text(versions(phase))
                    .font(.callout)
                    .monospacedDigit()
                    .foregroundStyle(.secondary)
            }
        }
    }

    private func title(_ phase: UpdatePhase) -> String {
        phase.release.map { L("studio.updates.offer", $0.version) } ?? studio.updates.headline
    }

    private func versions(_ phase: UpdatePhase) -> String {
        let current = L("studio.updates.current", studio.updates.currentVersion)
        guard let date = phase.release?.publishedAt else { return current }
        let style = Date.FormatStyle(date: .long, time: .omitted).locale(Locale(identifier: Localization.current))
        return current + " · " + L("studio.updates.published", date.formatted(style))
    }
}

/// Buttons, or how far the installation has come.
private struct UpdateActions: View {
    let phase: UpdatePhase
    @Environment(Studio.self) private var studio
    @Environment(\.openURL) private var openURL

    var body: some View {
        let updates = studio.updates
        switch phase {
        case .available:
            HStack {
                Button(L("studio.updates.skip")) {
                    updates.skip()
                    studio.close(.update)
                }
                Spacer()
                later
                Button(L("studio.updates.install")) { updates.install() }.keyboardShortcut(.defaultAction)
            }
        case .downloading, .verifying, .installing, .relaunching:
            UpdateProgress(phase: phase) { updates.cancel() }
        case .failed:
            VStack(alignment: .leading, spacing: 12) {
                if let explanation = updates.explanation { Notice(explanation) }
                HStack {
                    Button(L("studio.updates.details")) { copyDetails() }
                    Spacer()
                    Button(L("studio.updates.page")) { openURL(updates.downloadPage) }
                    Button(L("action.retry")) { updates.retry() }.keyboardShortcut(.defaultAction)
                }
            }
        case .idle, .checking:
            HStack {
                Spacer()
                later
            }
        case .upToDate:
            HStack {
                Spacer()
                Button(L("action.done")) { studio.close(.update) }.keyboardShortcut(.defaultAction)
            }
        }
    }

    private var later: some View {
        Button(L("studio.later")) { studio.close(.update) }.keyboardShortcut(.cancelAction)
    }

    private func copyDetails() {
        guard let details = studio.updates.details else { return }
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(details, forType: .string)
    }
}

/// A bar for the download and for the steps after it, which are too short to be measured.
private struct UpdateProgress: View {
    let phase: UpdatePhase
    let cancel: () -> Void

    var body: some View {
        HStack(alignment: .bottom, spacing: 10) {
            VStack(alignment: .leading, spacing: 6) {
                Text(text)
                    .font(.callout)
                    .monospacedDigit()
                    .foregroundStyle(.secondary)
                ProgressView(value: fraction).progressViewStyle(.linear)
            }
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(text)
            .accessibilityAddTraits(.updatesFrequently)
            if !phase.isReplacing {
                Button(L("action.cancel"), action: cancel).keyboardShortcut(.cancelAction)
            }
        }
    }

    private var fraction: Double? {
        if case .downloading(_, let fraction) = phase { fraction } else { nil }
    }

    private var text: String {
        switch phase {
        case .downloading(_, let fraction): L("studio.updates.downloading", Int(fraction * 100))
        case .verifying: L("studio.updates.verifying")
        case .relaunching: L("studio.updates.relaunching")
        default: L("studio.updates.installing")
        }
    }
}
