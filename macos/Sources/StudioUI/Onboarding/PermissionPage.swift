import ScreenshotKit
import SwiftUI

struct PermissionPage: View {
    @Environment(Studio.self) private var studio

    var body: some View {
        let model = studio.onboarding
        OnboardingPage(
            title: L(model.isAllowed ? "studio.permission.granted" : "studio.permission.title"),
            text: L("studio.permission.text")
        ) {
            if model.isAllowed {
                Image(systemName: "checkmark.circle.fill")
                    .font(.system(size: 60))
                    .symbolRenderingMode(.hierarchical)
                    .foregroundStyle(.green)
                    .transition(.scale(scale: 0.8).combined(with: .opacity))
            } else {
                AppIcon(size: 72)
            }
        } content: {
            VStack(spacing: 14) {
                if !model.isAllowed { PermissionSteps() }
                if model.showsHelp { ManualAddCard() }
                if model.isStuck {
                    HStack(spacing: 4) {
                        Text(L("studio.permission.stuck")).foregroundStyle(.secondary)
                        Button(L("studio.permission.restart")) { model.restartApp() }.buttonStyle(.link)
                    }
                    .font(.callout)
                }
            }
        }
        .glides(with: model.isAllowed)
        .glides(with: model.showsHelp)
        .glides(with: model.isStuck)
        .task {
            while !Task.isCancelled, !model.isAllowed {
                model.look()
                try? await Task.sleep(for: .seconds(1))
            }
        }
        .onChange(of: model.isAllowed) { _, isAllowed in
            guard isAllowed else { return }
            model.permissionArrived()
            Announcement.say(L("studio.permission.granted"))
        }
        .task(id: model.isAllowed) {
            // Long enough to see that it worked.
            guard model.isAllowed, (try? await Task.sleep(for: .seconds(1.6))) != nil else { return }
            if model.step == .permission { model.advance() }
        }
    }
}

/// What to do in System Settings, with the names the running system uses.
private struct PermissionSteps: View {
    var body: some View {
        GroupBox {
            VStack(alignment: .leading, spacing: 10) {
                step(1, L("studio.permission.step.ask"))
                step(2, L("studio.permission.step.switch", L("permission.screen.name")))
                step(3, L("studio.permission.step.reopen"))
            }
            .padding(8)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    private func step(_ number: Int, _ text: String) -> some View {
        Label {
            Text(text).fixedSize(horizontal: false, vertical: true)
        } icon: {
            Image(systemName: "\(number).circle.fill")
                .symbolRenderingMode(.hierarchical)
                .foregroundStyle(.tint)
                .font(.title3)
        }
    }
}

/// For a system list the app is missing from.
private struct ManualAddCard: View {
    var body: some View {
        GroupBox {
            HStack(spacing: 14) {
                AppFileIcon()
                    .frame(width: 56, height: 56)
                    .accessibilityLabel(L("studio.permission.drag.icon"))
                    // From there it can be copied and pasted, for whoever cannot drag it.
                    .accessibilityAction(named: L("thumbnail.reveal")) {
                        NSWorkspace.shared.activateFileViewerSelecting([AppIdentity.appBundle.bundleURL])
                    }
                VStack(alignment: .leading, spacing: 3) {
                    Text(L("studio.permission.drag.title")).fontWeight(.semibold)
                    Text(L("studio.permission.drag.text"))
                        .font(.callout)
                        .foregroundStyle(.secondary)
                        .fixedSize(horizontal: false, vertical: true)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .padding(6)
        }
    }
}
