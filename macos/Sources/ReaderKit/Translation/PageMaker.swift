import CoreGraphics
import Foundation
import ScreenshotCore
import ScreenshotKit

/// Finds out everything about the texts of a picture that can be known without a translation.
struct PageMaker {
    /// With less than this part of its letters left to translate, a page is in the wanted language already.
    private static let leastShare = 0.15

    let target: String
    /// For a page that is in the wanted language already.
    let second: String
    /// When the user knows better.
    let source: String?
    let glossary: Glossary

    /// Everything beyond what the app may send back later stays as it is.
    func page(of findings: Findings) -> TranslationPage {
        let cutter = PieceCutter(seen: findings.lines, blocks: findings.arrangement.blocks)
        var pieces = findings.arrangement.blocks.flatMap { cutter.pieces(of: $0) }
        for index in ShortcutFinder.shortcuts(in: pieces).union(IconFinder.icons(in: pieces, findings.lines)) { pieces[index].isKept = true }
        var blocks: [PageBlock] = [], letters = 0
        for piece in pieces {
            letters += piece.text.utf16.count
            guard blocks.count < CheckedTranslation.mostBlocks, letters <= CheckedTranslation.mostLetters else { break }
            blocks.append(PageBlock(
                id: blocks.count + 1, kind: piece.kind, text: piece.text, area: piece.area, lines: piece.lines, language: nil,
                isKept: piece.isKept))
        }
        return page(blocks, findings.secrets.filter { $0.kind.isConfidential })
    }

    /// The same page once more, because the user wants to read it in another language or has changed the glossary.
    func page(from page: TranslationPage) -> TranslationPage {
        let words = GlossaryWords(glossary)
        let blocks = page.blocks.map { block in
            var block = block
            // Code was found out with the lines around it. A single word may have got a translation since then.
            block.isKept = block.isKept && block.language == nil && !words.appear(in: block.text)
            return block
        }
        return self.page(blocks, page.secrets)
    }

    /// The blocks that are kept already have nothing in them to translate. They have no language.
    private func page(_ blocks: [PageBlock], _ secrets: [FoundSecret]) -> TranslationPage {
        var blocks = blocks
        let fixed = glossary.entries.map { TranslationTerm(word: $0.word, translation: $0.translation) }
        let passages = Passage.all(of: blocks, terms: fixed)
        // What the markers stand for says nothing about the language.
        let texts: [String?] = zip(blocks, passages).map { block, passage in block.isKept ? nil : passage?.open }
        let finder = LanguageFinder(texts.compactMap(\.self), chosen: source)
        for index in blocks.indices { blocks[index].language = texts[index].flatMap { finder.language(of: $0) } }

        let weights = texts.map { text in text.map { LanguageFinder.weight(of: $0) } ?? 0 }
        func isIn(_ language: String, _ index: Int) -> Bool { blocks[index].language.map { isSameLanguage(one: $0, other: language) } ?? false }
        let left = blocks.indices.reduce(0) { $0 + (isIn(target, $1) ? 0 : weights[$1]) }
        let isThere = Double(left) < Self.leastShare * Double(weights.reduce(0, +)) && !isSameLanguage(one: target, other: second)
        let goal = isThere ? second : target
        var amounts: [String: Int] = [:]
        for index in blocks.indices {
            blocks[index].isKept = texts[index] == nil || isIn(goal, index)
            if !blocks[index].isKept, let language = blocks[index].language { amounts[language, default: 0] += weights[index] }
        }
        // What people read as "from English to Chinese" is about the text that changes.
        let most = amounts.max { ($0.value, $1.key) < ($1.value, $0.key) }?.key
        return TranslationPage(blocks: blocks, source: most ?? finder.main, target: goal, secrets: secrets)
    }

    /// Where the e-mail addresses and phone numbers of a page are, that somebody else has read. Only their lines are known.
    static func contacts(on page: TranslationPage) -> [CGRect] {
        page.blocks.filter { block in findSecrets(text: block.text).contains { $0.kind == .email || $0.kind == .phone } }.flatMap { block in
            block.lines.isEmpty ? [block.area] : block.lines
        }
    }
}

extension Passage {
    /// The text without what has to stay.
    fileprivate var open: String {
        kept.indices.reduce(marked) { $0.replacingOccurrences(of: "⟦\($1 + 1)⟧", with: " ") }
    }
}

extension FoundSecret.Kind {
    /// Card numbers and keys. Nobody else may see them unless the user agrees.
    var isConfidential: Bool { self == .card || self == .key }
}
