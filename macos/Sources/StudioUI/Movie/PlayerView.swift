import AVFoundation
import SwiftUI

/// Nothing but the pictures of a movie. The controls below it are ours.
struct PlayerView: NSViewRepresentable {
    let player: AVPlayer
    /// The part of the picture to show, from 0 to 1 in both directions.
    let part: CGRect

    func makeNSView(context: Context) -> PlayerLayerView { PlayerLayerView(player) }
    func updateNSView(_ view: PlayerLayerView, context: Context) { view.part = part }
    static func dismantleNSView(_ view: PlayerLayerView, coordinator: ()) { view.release() }
}

final class PlayerLayerView: NSView {
    private let pictures = AVPlayerLayer()
    var part = CGRect(x: 0, y: 0, width: 1, height: 1) { didSet { if part != oldValue { needsLayout = true } } }

    init(_ player: AVPlayer) {
        super.init(frame: .zero)
        wantsLayer = true
        pictures.player = player
        pictures.videoGravity = .resize
        layer?.masksToBounds = true
        layer?.addSublayer(pictures)
    }

    @available(*, unavailable) required init?(coder: NSCoder) { fatalError() }

    override func layout() {
        super.layout()
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        // The part fills the view, and the rest of the picture lies outside of it.
        let whole = CGSize(width: bounds.width / part.width, height: bounds.height / part.height)
        pictures.frame = CGRect(x: -part.minX * whole.width, y: (part.maxY - 1) * whole.height, width: whole.width, height: whole.height)
        CATransaction.commit()
    }

    func release() { pictures.player = nil }
}
