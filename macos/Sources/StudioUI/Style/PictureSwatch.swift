import ScreenshotKit
import SwiftUI

/// The user's own picture, or a plus sign as long as there is none. An image can be dropped onto it.
struct PictureSwatch: View {
    let isChosen: Bool
    let intake: PictureImport
    /// Lets the user look for a picture.
    let browse: () -> Void
    @Environment(Studio.self) private var studio
    @State private var thumbnail: CGImage?
    @State private var isTargeted = false

    var body: some View {
        let id = studio.preferences[Key.backdropPicture], isShown = thumbnail != nil && !intake.isUnderway
        Swatch(name: L(thumbnail == nil ? "studio.picture.add" : "studio.backdrop.picture"), isChosen: isChosen, isTargeted: isTargeted) {
            if thumbnail == nil { browse() } else { studio.preferences[Key.backdrop] = .picture }
        } sample: {
            ZStack {
                Rectangle().fill(.quaternary)
                if intake.isUnderway {
                    ProgressView().controlSize(.mini)
                } else if let thumbnail {
                    Image(decorative: thumbnail, scale: 2).resizable().scaledToFill().transition(.opacity)
                } else {
                    Image(systemName: "plus").font(.system(size: 11, weight: .medium))
                }
            }
        }
        .glides(with: isShown)
        .onDrop(of: HistoryImport.types, isTargeted: $isTargeted) { providers in
            guard let provider = providers.first else { return false }
            intake.take(provider, for: studio)
            return true
        }
        .task(id: id) { thumbnail = await BackdropPicture.thumbnail(of: id) }
    }
}
