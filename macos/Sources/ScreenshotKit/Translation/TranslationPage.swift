import CoreGraphics
import Foundation

/// The text of a picture, ready to be translated. Places are in pixels of the region that was read, from its top left
/// corner.
public struct TranslationPage: Codable, Sendable, Equatable {
    /// In the order people read them.
    public var blocks: [PageBlock]
    /// BCP 47: the language of most of the text. Nil when nobody can tell, or when there is no text.
    public var source: String?
    /// BCP 47: what it is translated into. This is the second language if the text was in the first one already.
    public var target: String
    /// Card numbers and keys. Nothing of what they say is part of this.
    public var secrets: [FoundSecret]
    /// Where e-mail addresses and phone numbers are. No model gets to see them in the picture.
    public var contacts: [CGRect]

    public init(
        blocks: [PageBlock] = [], source: String? = nil, target: String, secrets: [FoundSecret] = [], contacts: [CGRect] = []
    ) {
        self.blocks = blocks
        self.source = source
        self.target = target
        self.secrets = secrets
        self.contacts = contacts
    }
}

/// Lines that are translated together.
public struct PageBlock: Codable, Sendable, Equatable, Identifiable {
    /// Different for every block of a page.
    public var id: Int
    public var kind: TextBlock.Kind
    /// The original.
    public var text: String
    public var area: CGRect
    /// The box of each line.
    public var lines: [CGRect]
    /// BCP 47. Nil when nobody can tell.
    public var language: String?
    /// It stays as it is: an address, code, a number, or text that is in the wanted language already.
    public var isKept: Bool
    /// Where the bullet or the number in front of the text is. It is no part of the text and stays, even if it is as close as a letter.
    public var mark: CGRect?

    public init(
        id: Int, kind: TextBlock.Kind, text: String, area: CGRect, lines: [CGRect], language: String?, isKept: Bool, mark: CGRect? = nil
    ) {
        self.id = id
        self.kind = kind
        self.text = text
        self.area = area
        self.lines = lines
        self.language = language
        self.isKept = isKept
        self.mark = mark
    }
}

/// A block whose translation is written where the original was.
public struct LetteredBlock: Codable, Sendable, Equatable, Identifiable {
    /// Who has translated it.
    public enum Origin: String, Codable, Sendable { case system, model, dictionary, user }

    /// That of the `PageBlock`.
    public var id: Int
    /// The translation.
    public var text: String
    /// Where its picture belongs, in whole pixels of the region. Empty when the translation cannot be written there, for
    /// instance because the original is slanted: then it can only be read apart from the picture.
    public var area: CGRect
    /// Where its picture is in the atlas, just as large.
    public var place: CGRect
    /// Not everything has found room.
    public var isTruncated: Bool
    public var origin: Origin

    public init(id: Int, text: String, area: CGRect, place: CGRect, isTruncated: Bool, origin: Origin) {
        self.id = id
        self.text = text
        self.area = area
        self.place = place
        self.isTruncated = isTruncated
        self.origin = origin
    }
}
