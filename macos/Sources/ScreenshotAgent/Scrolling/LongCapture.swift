import AppKit
import Export
import ScreenshotKit

/// Puts everything the user scrolls through an area together to one long image.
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
            case .turn: self?.turn()
            }
        }
        frame.appear()
        panel.appear()
        listen(isHorizontal: false)
    }

    func cancel() {
        run?.work?.cancel()
        run?.client?.cancel()
        end()
    }

    /// Down or sideways. Begins anew, because pictures so far were put together the other way.
    private func turn() {
        guard let run else { return }
        run.work?.cancel()
        run.client?.cancel()
        run.client = nil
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
                    let progress = try await client.add(picture)
                    guard !Task.isCancelled else { return }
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

    private func finish() {
        guard let run, let client = run.client else { return cancel() }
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

        init(selection: Selection, area: CGRect, display: Display, panel: ScrollPanel, frame: ScrollFrame) {
            self.selection = selection
            self.area = area
            self.display = display
            self.panel = panel
            self.frame = frame
        }
    }
}
