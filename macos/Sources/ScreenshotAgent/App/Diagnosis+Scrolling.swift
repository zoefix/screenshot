import AppKit
import ScreenshotKit

/// Lets a page of its own scroll by itself, all the way: from the wheel through the system to the pictures that the encoder service puts together.
/// Without the permission for the wheel there is nothing to check, and this never asks for it.
extension Diagnosis {
    private static let area = CGSize(width: 320, height: 300), page: CGFloat = 1500, patience = Duration.seconds(40)

    func checkScrolling() async {
        guard ScrollPermission.isGranted else { return print("Scrolling by itself: skipped, because macOS does not allow it.") }
        guard let screen = NSScreen.main else { return }
        let display = screen.display, corner = CGPoint(x: screen.visibleFrame.minX + 20, y: screen.visibleFrame.maxY - Self.area.height - 20)
        let window = NSWindow(contentRect: CGRect(origin: corner, size: Self.area), styleMask: .borderless, backing: .buffered, defer: false)
        // Right below the frame that is around the area.
        window.level = .mainMenu
        window.isReleasedWhenClosed = false
        let view = NSScrollView(frame: CGRect(origin: .zero, size: Self.area))
        view.documentView = StripedPage(frame: CGRect(x: 0, y: 0, width: Self.area.width, height: Self.page))
        view.verticalScrollElasticity = .none
        window.contentView = view
        window.orderFrontRegardless()
        let area = Desktop.flipped(window.frame), frame = ScrollFrame(around: area, on: display)
        frame.appear()
        defer {
            frame.disappear()
            window.close()
        }
        do {
            try await Task.sleep(for: .milliseconds(300))
            let middle = CGPoint(x: window.frame.midX, y: window.frame.midY)
            guard NSWindow.windowNumber(at: middle, belowWindowWithWindowNumber: 0) == window.windowNumber else {
                return problem("Scrolling by itself: something is in front of the page.")
            }
            let start = ContinuousClock.now, wanted = Int(Self.page * display.scale)
            let outcome = try await scroll(area, on: display)
            let seconds = (ContinuousClock.now - start) / .seconds(1)
            if outcome.ending == .end, outcome.length == wanted {
                print("Scrolling by itself: \(wanted) rows to the end in \(String(format: "%.1f", seconds)) seconds.")
            } else if Machine.isVirtual, outcome.ending == .stuck {
                print("Scrolling by itself: the wheel does not turn in this virtual machine.")
            } else {
                let reason = outcome.ending?.rawValue ?? "it took too long"
                problem("Scrolling by itself has stopped after \(outcome.length) rows of \(wanted): \(reason).")
                print("  " + outcome.trail.suffix(60).joined(separator: ", "))
            }
        } catch {
            problem("Scrolling by itself failed: \(error)")
        }
    }

    private func scroll(_ area: CGRect, on display: Display) async throws -> Outcome {
        let client = try await StitchClient(job: StitchJob(
            width: Int(area.width * display.scale), height: Int(area.height * display.scale), isHorizontal: false, scale: display.scale))
        defer { client.cancel() }
        let outcome = Outcome(), start = ContinuousClock.now
        func note(_ words: String) { outcome.trail.append(String(format: "%.2f ", (ContinuousClock.now - start) / .seconds(1)) + words) }
        let turner = PageTurner(
            in: area, isHorizontal: false, scale: display.scale, last: nil, controls: nil, wheel: NotedWheel { note("\($0)") },
            surroundings: NobodyAround())
        turner.onEnd = { outcome.ending = $0 }
        let pictures = Task {
            do {
                let source = SystemScrollSource(showsOwnWindows: true)
                for try await picture in source.pictures(of: area, on: display, colorSpace: CGDisplayCopyColorSpace(display.id)) {
                    turner.look()
                    let progress = try await client.add(picture)
                    outcome.length = progress.length
                    note("\(progress.result) \(progress.position)")
                    turner.saw(progress)
                }
            } catch {
                outcome.failure = error
            }
        }
        defer {
            turner.stop()
            pictures.cancel()
        }
        turner.start()
        while outcome.ending == nil, ContinuousClock.now - start < Self.patience {
            if let failure = outcome.failure { throw failure }
            try await Task.sleep(for: .milliseconds(50))
        }
        return outcome
    }

    private final class Outcome {
        var ending: ScrollEnding?
        var failure: (any Error)?
        /// Rows of the image so far.
        var length = 0
        /// When it was turned by how many points, and what came of it.
        var trail: [String] = []
    }
}

private final class NotedWheel: ScrollWheel {
    private let wheel = SystemWheel()
    private let onTurn: (Int) -> Void

    init(onTurn: @escaping (Int) -> Void) { self.onTurn = onTurn }

    func turn(by points: Int, isHorizontal: Bool, at place: CGPoint) {
        onTurn(points)
        wheel.turn(by: points, isHorizontal: isHorizontal, at: place)
    }
}

/// Only the page counts, and nobody touches anything.
private final class NobodyAround: ScrollSurroundings {
    let pointer = CGPoint.zero
    var onTouch: ((CGPoint) -> Void)?
    var isWatching = false
    func window(at place: CGPoint) -> Int { 1 }
    func owner(of window: Int) -> pid_t? { nil }
}

/// No two of its stripes are alike.
private final class StripedPage: NSView {
    private static let height: CGFloat = 5

    override var isFlipped: Bool { true }

    override func draw(_ dirtyRect: NSRect) {
        for index in Int(max(dirtyRect.minY, 0) / Self.height)...Int(max(dirtyRect.maxY, 0) / Self.height) {
            let color = UInt32(truncatingIfNeeded: index &* 0x9E37_79B1)
            let parts = [24, 16, 8].map { CGFloat(color >> UInt32($0) & 0xFF) / 255 }
            NSColor(srgbRed: parts[0], green: parts[1], blue: parts[2], alpha: 1).setFill()
            CGRect(x: 0, y: CGFloat(index) * Self.height, width: bounds.width, height: Self.height).fill()
        }
    }
}
