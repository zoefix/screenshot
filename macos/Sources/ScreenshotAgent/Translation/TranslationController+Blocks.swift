import AppKit
import ScreenshotKit

/// What can be done with a single block: finding it, reading all of it, and changing its words.
extension TranslationController {
    /// How long the pointer has to rest on words that do not fit into their place.
    private static let rest = Duration.milliseconds(450)

    /// Everything that was read can be pressed, also what stays as it is.
    func offerBlocks() {
        guard let page = translation.page else { return }
        surface.offer(page.blocks.map { block -> TranslationSurface.Target in
            var place = block.area
            if let area = translation.words[block.id]?.block.area, !area.isEmpty { place = place.union(area) }
            return TranslationSurface.Target(id: block.id, place: place, words: translation.words(for: block), original: block.text)
        })
        surface.mark(pointed, .hovered)
        select(isWalking ? focused : nil)
    }

    private func select(_ id: Int?) {
        surface.selected = id
        surface.mark(id, .focused)
    }

    // MARK: Pointer

    func hovered(_ id: Int?) {
        guard id != pointed else { return }
        pointed = id
        surface.mark(id, .hovered)
        if id != nil { stopWalking() }
        hideNote()
        guard let id, card == nil, hiddenWords(of: id) != nil else { return }
        resting = Task { [weak self] in
            guard (try? await Task.sleep(for: Self.rest)) != nil else { return }
            self?.showNote(of: id)
        }
    }

    /// Opens the card of a block, or closes the one that is open.
    func clicked(_ id: Int?) {
        let last = card?.id
        closeCard()
        if let id, id != last { openCard(of: id) }
    }

    // MARK: Keyboard

    /// From one block to the next, in the order people read them.
    func walk(_ step: Int) {
        let ids = (translation.page?.blocks ?? []).map(\.id)
        guard !ids.isEmpty else { return NSSound.beep() }
        let last = focused.flatMap { ids.firstIndex(of: $0) }, first = step > 0 ? 0 : ids.count - 1
        let id = ids[last.map { ($0 + step + ids.count) % ids.count } ?? first]
        focused = id
        isWalking = true
        select(id)
        hideNote()
        if hiddenWords(of: id) != nil { showNote(of: id) }
        guard let block = translation.block(id) else { return }
        NSAccessibility.post(
            element: NSApp as Any, notification: .announcementRequested, userInfo: [.announcement: translation.words(for: block)])
    }

    /// The next Tab goes on from where the last one was.
    private func stopWalking() {
        guard isWalking else { return }
        isWalking = false
        select(nil)
    }

    // MARK: Words without enough room

    private func hiddenWords(of id: Int) -> String? {
        guard !translation.restored.contains(id), let block = translation.words[id]?.block else { return nil }
        return block.isTruncated || block.area.isEmpty ? block.text : nil
    }

    private func showNote(of id: Int) {
        guard card == nil, note == nil, let words = hiddenWords(of: id), let area = surface.area(of: id) else { return }
        let note = GlassNote(GlassNote.words(words, size: 13, width: 360, lines: 14), level: panel.level), size = note.frame.size
        let place = onDesktop(area)
        note.place(at: Placement.badge(size: size, around: place, in: limits(at: place.center)))
        self.note = note
        environment.present(note, panel)
    }

    func hideNote() {
        resting?.cancel()
        resting = nil
        note?.disappear(seconds: 0)
        note = nil
    }

    // MARK: Card

    func openCard(of id: Int) {
        guard let content = cardContent(of: id), let area = surface.area(of: id) else { return }
        closeCard()
        hideNote()
        focused = id
        let card = BlockCard(id, content, level: panel.level), place = onDesktop(area)
        card.onWrite = { [weak self] in self?.translation.write($0, into: id) }
        card.onLeave = { [weak self] in self?.closeCard(keepsText: false) }
        card.onCopy = { [weak self] in self?.copy($0) }
        card.onRestore = { [weak self] in self?.translation.restore(id, $0) }
        card.onLearn = { [weak self] in self?.translation.learn($0) ?? false }
        card.onCommand = { [weak self] in self?.perform($0) }
        self.card = card
        card.place(beside: place, in: limits(at: place.center))
        environment.present(card, panel)
        environment.focus(card)
        card.appear(isCalm: isCalm)
    }

    /// What was typed gets into the picture unless the user wants to leave it.
    func closeCard(keepsText: Bool = true) {
        guard let card else { return }
        self.card = nil
        if keepsText, let text = card.changedText { translation.write(text, into: card.id) }
        // The words may come when the user is typing somewhere else already.
        if environment.hasKeyboard(card) { environment.focus(panel) }
        card.disappear(seconds: isCalm ? 0 : 0.12)
    }

    func cardContent(of id: Int) -> BlockCard.Content? {
        translation.block(id).map { block in
            BlockCard.Content(
                original: block.text, translation: translation.words[id]?.block.text ?? block.text, isRestored: translation.restored.contains(id))
        }
    }
}
