import SwiftUI

/// The icon of the app that contains Studio.
struct AppIcon: View {
    let size: CGFloat
    @State private var image = AppIconFile.plain ?? NSImage()

    var body: some View {
        Image(nsImage: image)
            .resizable()
            .onAppear { AppIconFile.load(size) { image = $0 } }
            .frame(width: size, height: size)
            .accessibilityHidden(true)
    }
}
