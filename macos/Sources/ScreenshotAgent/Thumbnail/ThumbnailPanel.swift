import AppKit

final class ThumbnailPanel: NSPanel {
    var thumbnail: Thumbnail
    let content: ThumbnailView

    init(_ thumbnail: Thumbnail, seconds: Int) {
        self.thumbnail = thumbnail
        content = ThumbnailView(thumbnail, seconds: seconds)
        super.init(contentRect: .zero, styleMask: [.borderless, .nonactivatingPanel], backing: .buffered, defer: false)
        collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .stationary, .ignoresCycle]
        isOpaque = false
        backgroundColor = .clear
        hasShadow = false
        hidesOnDeactivate = false
        isReleasedWhenClosed = false
        becomesKeyOnlyIfNeeded = true
        contentView = content
    }

    override var canBecomeKey: Bool { true }

    private var isCalm: Bool { NSWorkspace.shared.accessibilityDisplayShouldReduceMotion }

    /// Flies from the place the image was taken to the corner.
    func enter(from origin: CGRect, to target: CGRect) {
        guard !isCalm else {
            setFrame(target, display: true)
            alphaValue = 0
            orderFrontRegardless()
            return animate(0.2) { $0.alphaValue = 1 }
        }
        setFrame(origin.insetBy(dx: -ThumbnailLayout.shadow, dy: -ThumbnailLayout.shadow), display: true)
        orderFrontRegardless()
        NSAnimationContext.runAnimationGroup { context in
            context.duration = 0.35
            context.timingFunction = CAMediaTimingFunction(controlPoints: 0.2, 0.9, 0.25, 1)
            animator().setFrame(target, display: true)
        }
    }

    func glide(to target: CGRect) {
        guard frame != target else { return }
        guard !isCalm else { return setFrame(target, display: true) }
        NSAnimationContext.runAnimationGroup { context in
            context.duration = 0.25
            context.timingFunction = CAMediaTimingFunction(name: .easeInEaseOut)
            animator().setFrame(target, display: true)
        }
    }

    func leave(toRight: Bool) {
        content.stopTimer()
        ignoresMouseEvents = true
        let target = frame.offsetBy(dx: isCalm ? 0 : toRight ? 60 : -60, dy: 0)
        NSAnimationContext.runAnimationGroup { context in
            context.duration = 0.2
            context.timingFunction = CAMediaTimingFunction(name: .easeIn)
            animator().alphaValue = 0
            animator().setFrame(target, display: false)
        } completionHandler: {
            MainActor.assumeIsolated {
                self.content.release()
                self.contentView = nil
                self.close()
            }
        }
    }

    private func animate(_ duration: Double, _ change: (ThumbnailPanel) -> Void) {
        NSAnimationContext.runAnimationGroup { context in
            context.duration = duration
            change(animator())
        }
    }
}
