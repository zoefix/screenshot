import ScreenshotKit
import SwiftUI

/// A first screenshot, of something that is made for it.
struct PracticePage: View {
    @Environment(Studio.self) private var studio

    var body: some View {
        let model = studio.onboarding
        OnboardingPage(
            title: L("studio.practice.title"),
            text: L(model.practiceShortcut == nil ? "studio.practice.text.button" : "studio.practice.text")
        ) {
            HStack(spacing: 6) {
                if let shortcut = model.practiceShortcut {
                    ForEach(shortcut.displayParts, id: \.self) { KeyCap(name: $0, isLarge: true) }
                } else {
                    SymbolTile(symbol: "viewfinder", color: .blue, size: 64)
                }
            }
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(model.practiceShortcut?.spokenText ?? "")
            .accessibilityHidden(model.practiceShortcut == nil)
        } content: {
            VStack(spacing: 12) {
                PracticeScene()
                Button(L("studio.practice.start")) { model.capture() }.buttonStyle(.link).keyboardShortcut(.defaultAction)
            }
        }
    }
}

/// A page on a colored surface, with edges the selection can snap to.
private struct PracticeScene: View {
    private static let scale: CGFloat = 0.62

    var body: some View {
        let sample = SampleDocument.size, outline = RoundedRectangle(cornerRadius: 14, style: .continuous)
        let page = RoundedRectangle(cornerRadius: 10, style: .continuous)
        ZStack {
            if case .gradient(let stops, let angle) = Backdrop(.dawn, solid: "") {
                LinearGradient(stops, angle: angle, on: CGSize(width: 476, height: 230))
            }
            SampleDocument()
                .frame(width: sample.width * Self.scale, height: sample.height * Self.scale)
                .clipShape(page)
                .background { page.fill(.white).shadow(color: .black.opacity(0.35), radius: 10, y: 8) }
        }
        .frame(maxWidth: .infinity)
        .frame(height: 230)
        .clipShape(outline)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(L("studio.practice.scene"))
        .accessibilityAddTraits(.isImage)
    }
}

struct DonePage: View {
    @Environment(Studio.self) private var studio

    var body: some View {
        OnboardingPage(title: L("studio.done.title"), text: text) {
            Image(systemName: "checkmark.circle.fill")
                .font(.system(size: 60))
                .symbolRenderingMode(.hierarchical)
                .foregroundStyle(.green)
        } content: {
            GroupBox {
                Toggle(isOn: studio.preferences.binding(Key.launchAtLogin)) {
                    Text(L("studio.general.login")).frame(maxWidth: .infinity, alignment: .leading)
                }
                .toggleStyle(.switch)
                .padding(8)
            }
        }
        .onAppear { Announcement.say(L("studio.done.title")) }
    }

    private var text: String {
        let model = studio.onboarding
        if model.hasPractised { return L("studio.done.practised") }
        return model.practiceShortcut.map { L("studio.done.shortcut", $0.displayText) } ?? L("studio.done.menu")
    }
}
