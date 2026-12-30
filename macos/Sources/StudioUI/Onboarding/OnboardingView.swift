import ScreenshotKit
import SwiftUI

/// Three calm steps. The window can be closed at any time and continues where it has to.
struct OnboardingView: View {
    static let size = CGSize(width: 540, height: 580)

    @Environment(Studio.self) private var studio

    var body: some View {
        let model = studio.onboarding
        VStack(spacing: 0) {
            // On top of each other, so nothing moves while one step fades into the next.
            ZStack(alignment: .top) { page }
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
            HStack(spacing: 10) {
                StepIndicator(step: model.step)
                Spacer()
                OnboardingButtons()
            }
            .controlSize(.large)
            .padding(.horizontal, OnboardingPageLayout.margin)
            .padding(.bottom, 24)
        }
        .padding(.top, 16)
        .glides(with: model.step)
        .glides(with: model.isDone)
        // Dragging the icon into System Settings needs both windows in sight.
        .background { WindowFloat(isOn: model.step == .permission && model.hasAsked && model.showsHelp) }
    }

    @ViewBuilder private var page: some View {
        switch studio.onboarding.step {
        case .permission: PermissionPage()
        case .shortcuts: ShortcutPage()
        case .practice: if studio.onboarding.isDone { DonePage() } else { PracticePage() }
        }
    }
}

/// The buttons of a step. Return always presses the one that leads on.
private struct OnboardingButtons: View {
    @Environment(Studio.self) private var studio

    var body: some View {
        let model = studio.onboarding
        switch model.step {
        case .permission where model.isAllowed:
            onward(L("action.next")) { model.advance() }
        case .permission:
            Button(L("studio.later")) { studio.close(.onboarding) }.keyboardShortcut(.cancelAction)
            onward(L(model.hasAsked ? "action.openSettings" : "studio.permission.allow")) { model.askForPermission() }
        case .shortcuts:
            onward(L("action.next")) {
                studio.recorder.stop()
                model.advance()
            }
        case .practice where model.isDone:
            onward(L("action.done")) {
                model.finish()
                studio.close(.onboarding)
            }
        case .practice:
            Button(L("studio.onboarding.back")) { model.goBack() }
            Button(L("studio.onboarding.skip")) { model.advance() }.keyboardShortcut(.cancelAction)
        }
    }

    private func onward(_ title: String, _ action: @escaping () -> Void) -> some View {
        Button(title, action: action).buttonStyle(.borderedProminent).keyboardShortcut(.defaultAction)
    }
}

/// How far along the user is.
private struct StepIndicator: View {
    let step: OnboardingModel.Step

    var body: some View {
        HStack(spacing: 6) {
            ForEach(OnboardingModel.Step.allCases, id: \.self) { other in
                Capsule()
                    .fill(other.rawValue <= step.rawValue ? AnyShapeStyle(.tint) : AnyShapeStyle(.quaternary))
                    .frame(width: other == step ? 22 : 7, height: 7)
            }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(L("studio.onboarding.progress", step.rawValue + 1, OnboardingModel.Step.allCases.count))
    }
}

/// Keeps the window above those of other apps.
private struct WindowFloat: NSViewRepresentable {
    let isOn: Bool

    func makeNSView(context: Context) -> NSView { NSView() }
    func updateNSView(_ view: NSView, context: Context) { view.window?.level = isOn ? .floating : .normal }
}
