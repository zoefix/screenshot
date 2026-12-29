import SwiftUI

enum OnboardingPageLayout {
    static let margin: CGFloat = 32
    /// What a grouped form keeps free around itself.
    static let formMargin: CGFloat = 20
}

/// The part all steps have in common: a picture, what the step is about, and below it whatever there is to do.
struct OnboardingPage<Picture: View, Content: View>: View {
    let title: String
    let text: String
    var isForm = false
    @ViewBuilder var picture: Picture
    @ViewBuilder var content: Content

    var body: some View {
        VStack(spacing: 0) {
            VStack(spacing: 6) {
                picture.frame(height: 72)
                Text(title)
                    .font(.title.weight(.semibold))
                    .padding(.top, 6)
                    .accessibilityAddTraits(.isHeader)
                Text(text)
                    .foregroundStyle(.secondary)
                    .fixedSize(horizontal: false, vertical: true)
            }
            .multilineTextAlignment(.center)
            .padding(.horizontal, OnboardingPageLayout.margin)
            content
                .padding(.horizontal, OnboardingPageLayout.margin - (isForm ? OnboardingPageLayout.formMargin : 0))
                .padding(.top, isForm ? 0 : OnboardingPageLayout.formMargin)
        }
        .frame(maxWidth: .infinity)
    }
}
