import ScreenshotKit
import SwiftUI

/// The icon of the app that contains Studio.
struct AppIcon: View {
    private static let image = NSWorkspace.shared.icon(forFile: AppIdentity.appBundle.bundleURL.path)

    let size: CGFloat

    var body: some View {
        Image(nsImage: Self.image)
            .resizable()
            .frame(width: size, height: size)
            .accessibilityHidden(true)
    }
}
