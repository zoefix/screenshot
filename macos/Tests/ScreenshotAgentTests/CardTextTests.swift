import AppKit
import Testing
@testable import ScreenshotAgent

struct CardTextTests {
    private func height(_ text: String, inset: CGSize = .zero, tallest: CGFloat = 150) -> CGFloat {
        let card = CardText(size: 13.5, color: .white, width: 262, tallest: tallest, inset: inset, isEditable: true)
        card.string = text
        return card.fittingSize.height
    }

    @Test func itIsAsHighAsItsLines() {
        let one = height("把 Aurora 指向任何資料夾")
        let two = height("把 Aurora 指向任何資料夾，只重新建置你改過的部分。")
        let many = height(String(repeating: "把 Aurora 指向任何資料夾，只重新建置你改過的部分。", count: 20))
        #expect((14...24).contains(one) && abs(two - 2 * one) <= 2 && many == 150)
        let inset = CGSize(width: 9, height: 7)
        #expect(height("把 Aurora 指向任何資料夾", inset: inset) == one + 14)
        // This fits without the margins, but not with them.
        #expect(height("指向任何資料夾，只重新建置你改過的部分", inset: inset) == two + 14)
    }

    /// The system would look for what was typed behind the end of the shorter text, and throw.
    @Test func anotherTextLeavesNothingToUndo() throws {
        let card = CardText(size: 13.5, color: .white, width: 262, tallest: 150, isEditable: true)
        let window = NSWindow(contentRect: CGRect(x: 0, y: 0, width: 300, height: 200), styleMask: .borderless, backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        defer { window.close() }
        window.contentView?.addSubview(card)
        card.string = "把 Aurora 指向任何資料夾"
        card.focus()
        let view = try #require(window.firstResponder as? NSTextView), undo = try #require(view.undoManager)
        undo.groupsByEvent = false
        undo.beginUndoGrouping()
        view.insertText("x", replacementRange: view.selectedRange())
        undo.endUndoGrouping()
        let typed = card.string
        card.string = typed
        #expect(undo.canUndo, "it is still the same text")
        card.string = "短"
        #expect(!undo.canUndo && !undo.canRedo)
    }
}
