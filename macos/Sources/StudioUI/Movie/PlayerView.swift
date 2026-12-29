import AVFoundation
import SwiftUI

/// Nothing but the pictures of a movie. The controls below it are ours.
struct PlayerView: NSViewRepresentable {
    let player: AVPlayer

    func makeNSView(context: Context) -> PlayerLayerView { PlayerLayerView(player) }
    func updateNSView(_ view: PlayerLayerView, context: Context) {}
    static func dismantleNSView(_ view: PlayerLayerView, coordinator: ()) { view.release() }
}

final class PlayerLayerView: NSView {
    private let pictures = AVPlayerLayer()

    init(_ player: AVPlayer) {
        super.init(frame: .zero)
        wantsLayer = true
        pictures.player = player
        pictures.videoGravity = .resizeAspect
        layer?.addSublayer(pictures)
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    override func layout() {
        super.layout()
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        pictures.frame = bounds
        CATransaction.commit()
    }

    func release() { pictures.player = nil }
}
