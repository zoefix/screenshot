import AppKit
import Export
import ScreenshotKit

/// Puts everything that scrolls through an area together to one long image. The user scrolls, or the page turns by itself.
final class LongCapture {
    private let source: any ScrollSource
    private let preferences: Preferences
    private let delivery: ImageDelivery
    private var run: Run?

    init(source: any ScrollSource = SystemScrollSource(), preferences: Preferences, delivery: ImageDelivery) {
        self.source = source
        self.preferences = preferences
        self.delivery = delivery
    }

    var isRunning: Bool { run != nil }

    func start(_ selection: Selection) {
        cancel()
        // The part on the display that has most of it: pictures of two displays cannot be put together while they move.
        guard let display = selection.displays.max(by: { overlap($0, selection.rect) < overlap($1, selection.rect) }) else { return }
        let pixels = display.pixels(of: selection.rect.intersection(display.frame))
        guard pixels.width >= 40, pixels.height >= 40 else { return NSSound.beep() }
        let area = CGRect(
            x: display.frame.minX + pixels.minX / display.scale, y: display.frame.minY + pixels.minY / display.scale,
            width: pixels.width / display.scale, height: pixels.height / display.scale)
        let panel = ScrollPanel(beside: area), frame = ScrollFrame(around: area, on: display)
        run = Run(selection: selection, area: area, display: display, panel: panel, frame: frame)
        panel.onAction = { [weak self] action in
            switch action {
            case .finish: self?.finish()
            case .cancel: self?.cancel()
            case .turn: self?.changeDirection()
            case .play: self?.play()
            }
        }
        offerPlaying()
        listen(isHorizontal: false)
        frame.appear()
        panel.appear()
    }

    func cancel() {
        run?.work?.cancel()
        run?.client?.cancel()
        end()
    }

    /// Down or sideways. Begins anew, because pictures so far were put together the other way.
    private func changeDirection() {
        guard let run else { return }
        run.forgetTurner()
        run.work?.cancel()
        run.client?.cancel()
        run.client = nil
        run.progress = nil
        listen(isHorizontal: !run.isHorizontal)
    }

    private func listen(isHorizontal: Bool) {
        guard let run else { return }
        run.isHorizontal = isHorizontal
        run.panel.show(.ready, isHorizontal: isHorizontal)
        let area = run.area, display = run.display, source = source
        let colors = ExportSettings(preferences, style: run.selection.style).colorSpace(of: display.id)
        run.work = Task { [weak self, weak run] in
            do {
                let job = StitchJob(
                    width: Int((area.width * display.scale).rounded()), height: Int((area.height * display.scale).rounded()),
                    isHorizontal: isHorizontal, scale: display.scale)
                let client = try await StitchClient(job: job)
                guard !Task.isCancelled, let run else { return client.cancel() }
                run.client = client
                for try await picture in source.pictures(of: area, on: display, colorSpace: colors) {
                    run.turner?.look()
                    let progress = try await client.add(picture)
                    guard !Task.isCancelled else { return }
                    run.progress = progress
                    run.turner?.saw(progress)
                    run.panel.show(.scrolling(progress), isHorizontal: isHorizontal)
                    guard progress.result == .appended else { continue }
                    if let preview = await client.preview(size: ScrollPanel.previewPixels) { run.panel.show(preview) }
                }
            } catch is CancellationError {
                return
            } catch {
                self?.fail(error)
            }
        }
    }

    // MARK: Turning by itself

    /// Offers it if the user wants it and macOS seems to allow it, and looks again whether that is still so.
    private func offerPlaying() {
        guard preferences[Key.scrollsItself], let run else { return }
        run.panel.canPlay = ScrollPermission.isUsable(preferences)
        Task { [weak run, preferences] in
            await ScrollPermission.refresh(preferences)
            run?.panel.canPlay = ScrollPermission.isUsable(preferences)
        }
    }

    /// What the button does, and the space bar.
    private func play() {
        guard let run else { return }
        guard run.turner == nil else { return pause(.paused) }
        let turner = PageTurner(
            in: run.area, isHorizontal: run.isHorizontal, scale: run.display.scale, last: run.progress, controls: run.panel)
        turner.onEnd = { [weak self] in self?.pause($0) }
        run.turner = turner
        run.panel.show(isPlaying: true)
        turner.start()
    }

    /// The user decides how it goes on.
    private func pause(_ ending: ScrollEnding) {
        guard let run else { return }
        run.forgetTurner()
        let isRefused = ending == .stuck && !ScrollPermission.isAllowed(preferences)
        run.panel.show(isPlaying: false, because: isRefused ? .denied : ending)
    }

    // MARK: Ending

    private func finish() {
        guard let run, let client = run.client else { return cancel() }
        run.forgetTurner()
        run.work?.cancel()
        run.panel.show(.finishing, isHorizontal: run.isHorizontal)
        run.frame.disappear()
        run.work = Task { [weak self, delivery] in
            do {
                try await delivery.deliver(run.selection, area: run.area, display: run.display, from: client)
            } catch {
                self?.fail(error)
            }
            client.cancel()
            self?.end()
        }
    }

    private func fail(_ error: any Error) {
        cancel()
        if case CaptureError.noPermission = error { return StudioLink.show(.onboarding) }
        Log.capture.error("Long capture failed: \(String(describing: error), privacy: .public)")
        Toast.show(L("error.scroll"), symbol: "exclamationmark.triangle", seconds: 5)
    }

    private func end() {
        run?.forgetTurner()
        run?.frame.disappear()
        run?.panel.disappear()
        run = nil
    }

    private func overlap(_ display: Display, _ rect: CGRect) -> CGFloat {
        let part = display.frame.intersection(rect)
        return part.isNull ? 0 : part.width * part.height
    }

    private final class Run {
        let selection: Selection
        let area: CGRect
        let display: Display
        let panel: ScrollPanel
        let frame: ScrollFrame
        var client: StitchClient?
        var work: Task<Void, Never>?
        var isHorizontal = false
        /// Of the last picture.
        var progress: StitchProgress?
        /// Only while the page turns by itself.
        var turner: PageTurner?

        init(selection: Selection, area: CGRect, display: Display, panel: ScrollPanel, frame: ScrollFrame) {
            self.selection = selection
            self.area = area
            self.display = display
            self.panel = panel
            self.frame = frame
        }

        func forgetTurner() {
            turner?.stop()
            turner = nil
        }
    }
}
