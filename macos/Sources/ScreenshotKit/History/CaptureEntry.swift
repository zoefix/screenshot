import CoreGraphics
import Foundation

/// A capture as it is kept on this Mac: the pixels as they were, and apart from them what was done to them, so that
/// everything can still be changed later.
public struct CaptureEntry: Codable, Identifiable, Sendable, Equatable {
    public enum Kind: String, Codable, Sendable, CaseIterable {
        case selection, window, display
        /// One long image of something that scrolled.
        case long
        /// An image from elsewhere, opened to draw on it.
        case imported
    }

    public var id: String
    public var date: Date
    public var kind: Kind
    /// Of the one in the middle.
    public var appName: String?
    /// The bundle identifiers of all apps that can be seen, that one first, so that the user can keep some of them away from
    /// models. Nil for captures of versions that did not write it down.
    public var apps: [String]?
    /// Pixels.
    public var width: Int
    public var height: Int
    /// Pixels per point.
    public var scale: Double
    /// The image has the transparent corners of its window already.
    public var isShaped: Bool
    public var style: OutputStyle
    public var hasMarks: Bool
    /// What is written in the image, if the user wants to search for it.
    public var text: String?
    /// Only on disk until it has been edited: the user does not want a history.
    public var isTemporary: Bool

    public init(
        id: String = UUID().uuidString, date: Date = Date(), kind: Kind, appName: String?, apps: [String]? = nil, width: Int, height: Int,
        scale: Double, isShaped: Bool = false, style: OutputStyle, hasMarks: Bool = false, text: String? = nil, isTemporary: Bool = false
    ) {
        self.id = id
        self.date = date
        self.kind = kind
        self.appName = appName
        self.apps = apps
        self.width = width
        self.height = height
        self.scale = scale
        self.isShaped = isShaped
        self.style = style
        self.hasMarks = hasMarks
        self.text = text
        self.isTemporary = isTemporary
    }
}

extension OutputStyle: Codable {}
