import Foundation

/// What the settings say about corners, shadow and backdrop, read once so that a change halfway through cannot mix two of them.
/// Together with a style it makes a look.
public struct StyleSettings: Codable, Sendable, Equatable {
    public var followsSystemCorners: Bool
    public var cornerRadius: Double
    public var shadow: ShadowChoice
    /// Of a transparent image, on the left and on the right. Nil where nobody could choose yet: as much as the shadow takes by itself.
    public var shadowRoom: Double?
    public var backdrop: BackdropChoice
    /// `#RRGGBB`, only for a backdrop of a single color.
    public var color: String?
    /// The identifier of a picture in `BackdropPictures`, only for a backdrop that is one.
    public var picture: String?
    public var padding: Double
    public var ratio: OutputRatio
    /// As the user has typed it.
    public var watermark: String

    public init(_ preferences: Preferences) {
        followsSystemCorners = preferences[Key.followSystemCorners]
        cornerRadius = preferences[Key.cornerRadius]
        shadow = preferences[Key.shadow]
        shadowRoom = preferences[Key.shadowRoom]
        backdrop = preferences[Key.backdrop]
        color = backdrop == .solid ? preferences[Key.backdropColor] : nil
        picture = backdrop == .picture ? preferences[Key.backdropPicture] : nil
        padding = preferences[Key.backdropPadding]
        ratio = preferences[Key.outputRatio]
        watermark = preferences[Key.watermark]
    }

    /// What the user has chosen stays as it is where these settings have nothing.
    public func store(in preferences: Preferences) {
        preferences[Key.followSystemCorners] = followsSystemCorners
        preferences[Key.cornerRadius] = cornerRadius
        preferences[Key.shadow] = shadow
        if let shadowRoom { preferences[Key.shadowRoom] = shadowRoom }
        if let color { preferences[Key.backdropColor] = color }
        if let picture { preferences[Key.backdropPicture] = picture }
        preferences[Key.backdrop] = backdrop
        preferences[Key.backdropPadding] = padding
        preferences[Key.outputRatio] = ratio
        preferences[Key.watermark] = watermark
    }

    /// Whether the backdrop has what it needs. What was stored may be anything.
    var isComplete: Bool {
        switch backdrop {
        case .solid: color.flatMap { RGB(hex: $0) } != nil
        case .picture: picture.flatMap { UUID(uuidString: $0) } != nil
        default: true
        }
    }
}
