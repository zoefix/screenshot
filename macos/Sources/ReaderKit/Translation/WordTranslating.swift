import ScreenshotKit

/// Translates texts from one language into another. The system does it, and checks bring results of their own.
public protocol WordTranslating: Sendable {
    /// All of the texts are in the same language. Places that have to stay are marked in them, as in "Save as ⟦1⟧". `onResult`
    /// gets each translation as soon as it is there, in any order. Returns why there are not all of them, and nil when there are.
    func translate(
        _ texts: [NumberedText], from source: String, to target: String, onResult: @escaping @Sendable (NumberedText) async -> Void
    ) async -> TranslationProblem?
}

/// A text or its translation. Both have the same number.
public struct NumberedText: Sendable, Equatable {
    public var id: Int
    public var text: String

    public init(id: Int, text: String) {
        self.id = id
        self.text = text
    }
}
