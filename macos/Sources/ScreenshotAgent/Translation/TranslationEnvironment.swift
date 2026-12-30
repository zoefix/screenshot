import AppKit

/// A display as a translation needs to know it, in desktop points.
struct TranslationScreen: Equatable {
    var frame: CGRect
    /// Without the part that the camera housing covers.
    var usable: CGRect
    /// Without the menu bar and the Dock as well.
    var free: CGRect
}

/// What a translation needs from the outside. Checks replace it with a small stage of their own.
struct TranslationEnvironment {
    /// The display at a point of the desktop.
    var screen: (CGPoint) -> TranslationScreen
    var pointer: () -> CGPoint
    /// Shows a panel, or puts it above another one, with which it moves from then on.
    var present: (NSPanel, _ parent: NSPanel?) -> Void
    /// This panel gets the keyboard.
    var focus: (NSPanel) -> Void
    /// Whether this one has it.
    var hasKeyboard: (NSPanel) -> Bool = { $0.isKeyWindow }

    static let system = TranslationEnvironment(
        screen: { point in
            guard let screen = Desktop.screen(at: point) else { return TranslationScreen(frame: .zero, usable: .zero, free: .zero) }
            let frame = screen.display.frame, insets = screen.safeAreaInsets
            let usable = CGRect(
                x: frame.minX + insets.left, y: frame.minY + insets.top, width: frame.width - insets.left - insets.right,
                height: frame.height - insets.top - insets.bottom)
            return TranslationScreen(frame: frame, usable: usable, free: Desktop.flipped(screen.visibleFrame))
        },
        pointer: { Desktop.pointer },
        present: { panel, parent in
            if let parent { parent.addChildWindow(panel, ordered: .above) } else { panel.orderFrontRegardless() }
        },
        focus: { $0.makeKey() })
}

extension NSPanel {
    /// The way all panels of a translation are: there is nothing to see but what is in them, and the system leaves them alone.
    func behaveAsTranslation() {
        collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .ignoresCycle]
        isOpaque = false
        backgroundColor = .clear
        hidesOnDeactivate = false
        isReleasedWhenClosed = false
        animationBehavior = .none
    }

    /// Fades away, and is gone afterwards together with everything in it. `release` lets go of its pictures.
    func disappear(seconds: CFTimeInterval, _ release: @escaping @MainActor () -> Void = {}) {
        ignoresMouseEvents = true
        let end: @MainActor () -> Void = { [self] in
            parent?.removeChildWindow(self)
            orderOut(nil)
            release()
            contentView = nil
            close()
        }
        guard seconds > 0 else { return end() }
        NSAnimationContext.runAnimationGroup { context in
            context.duration = seconds
            animator().alphaValue = 0
        } completionHandler: {
            MainActor.assumeIsolated { end() }
        }
    }
}
