import AppKit
import ScreenshotCore
import ScreenshotKit

/// Marks inside of a flipped view: shows them, and puts an editor on top while a text is typed.
public final class MarkHost {
    private let view: NSView
    private let controller: MarkController
    private let stage = MarkStage()
    private let elements: MarkElements
    private var editor: (view: MarkTextEditor, id: UInt64)?
    /// The size for which the text that is being typed was measured.
    private var typedSize = 0.0
    private var isFollowing = false
    private var area = CGRect.zero
    private var frame = CGRect.zero

    /// `insert` gets the layer with the marks and the one with the handles, and puts them into those of the view.
    public init(view: NSView, controller: MarkController, insert: (_ content: CALayer, _ decoration: CALayer) -> Void) {
        self.view = view
        self.controller = controller
        elements = MarkElements(controller)
        insert(stage.content, stage.decoration)
        elements.frame = view.bounds
        elements.autoresizingMask = [.width, .height]
        elements.place = { [weak self] in self?.rect(inView: $0) ?? .zero }
        view.addSubview(elements)
    }

    public var isTyping: Bool { editor != nil }

    /// How long a mark takes to go away, in seconds.
    public var fadeOut: Double {
        get { stage.fadeOut }
        set { stage.fadeOut = newValue }
    }

    private var zoom: CGFloat { area.width > 0 ? frame.width / area.width : 1 }

    /// `area` is the visible part of the document, `frame` its place in the view. `isSettled` is false while the user is
    /// still zooming.
    public func show(
        _ background: MarkBackground?, area: CGRect, in frame: CGRect, cornerRadius: CGFloat = 0, isSettled: Bool = true
    ) {
        self.area = area
        self.frame = frame
        stage.show(
            background, area: area, in: frame, cornerRadius: cornerRadius, contentsScale: view.window?.backingScaleFactor ?? 2,
            isSettled: isSettled)
        // Several views may show parts of the same document, or nothing of it.
        if !area.isEmpty { controller.room = { [weak self] in self?.visibleArea ?? .zero } }
        refresh()
    }

    /// What can be seen of the document while a part of the view is scrolled away.
    private var visibleArea: CGRect {
        let visible = view.visibleRect.intersection(frame)
        guard !visible.isEmpty else { return area }
        return CGRect(origin: point(inDocument: visible.origin), size: CGSize(width: visible.width / zoom, height: visible.height / zoom))
    }

    public func refresh() {
        stage.update(controller.document)
        elements.refresh()
        guard let (editor, id) = editor, !isFollowing else { return }
        if let style = controller.document.selection()?.style {
            editor.show(size: style.size * zoom, color: textColor(of: id) ?? style.color, alignment: style.alignment)
            if style.size != typedSize {
                typedSize = style.size
                // Tells the document how much room the text takes now, which comes back here once more.
                isFollowing = true
                controller.typed(editor.string, in: id)
                isFollowing = false
                stage.update(controller.document)
            }
        }
        editor.place(at: textArea(of: id))
    }

    public func point(inDocument point: CGPoint) -> CGPoint {
        CGPoint(x: area.minX + (point.x - frame.minX) / zoom, y: area.minY + (point.y - frame.minY) / zoom)
    }

    public func rect(inView rect: CGRect) -> CGRect {
        CGRect(
            x: frame.minX + (rect.minX - area.minX) * zoom, y: frame.minY + (rect.minY - area.minY) * zoom, width: rect.width * zoom,
            height: rect.height * zoom)
    }

    public func type(_ id: UInt64) {
        endTyping()
        guard let selection = controller.document.selection(), selection.id == id else { return }
        let text = controller.document.text(id: id) ?? "", style = selection.style
        let editor = MarkTextEditor(text: text, size: style.size * zoom, color: textColor(of: id) ?? style.color, alignment: style.alignment)
        self.editor = (editor, id)
        typedSize = style.size
        editor.onTyped = { [weak self] in self?.controller.typed($0, in: id) }
        editor.onEnd = { [weak self] in self?.endTyping() }
        stage.hidden = id
        view.addSubview(editor)
        controller.typed(text, in: id)
        view.window?.makeFirstResponder(editor)
        editor.selectAll(nil)
    }

    public func endTyping() {
        guard let (editor, id) = editor else { return }
        self.editor = nil
        let text = editor.string
        editor.delegate = nil
        editor.removeFromSuperview()
        view.window?.makeFirstResponder(view)
        stage.hidden = nil
        controller.finishTyping(text, in: id)
    }

    public func release() {
        editor?.view.removeFromSuperview()
        editor = nil
        elements.removeFromSuperview()
        stage.release()
    }

    private func command(of id: UInt64) -> MarkCommand? {
        controller.document.marks().first { $0.id == id }?.commands.first { if case .text = $0 { true } else { false } }
    }

    private func textArea(of id: UInt64) -> CGRect {
        guard case .text(let area, _, _, _, _, _) = command(of: id) else { return rect(inView: controller.document.selection()?.area.rect ?? .zero) }
        return rect(inView: area.rect)
    }

    /// On a background it is not the color of the mark.
    private func textColor(of id: UInt64) -> UInt32? {
        guard case .text(_, _, _, let color, _, _) = command(of: id) else { return nil }
        return color
    }
}
