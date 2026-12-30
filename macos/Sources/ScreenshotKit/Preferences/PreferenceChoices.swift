import Foundation

public enum AppLanguage: String, CaseIterable, PreferenceValue {
    case system
    case traditionalChinese = "zh-Hant"
    case simplifiedChinese = "zh-Hans"
    case english = "en"
    case japanese = "ja"
}

public enum OutputStyle: String, CaseIterable, PreferenceValue {
    /// Rounded corners and a shadow on real transparency.
    case transparent
    /// The same on a backdrop, for apps that turn images into JPEG.
    case backdrop
    /// The pixels as they were on screen.
    case plain
}

public enum ShadowChoice: String, CaseIterable, PreferenceValue, Codable {
    case system, soft, none
}

public enum BackdropChoice: String, CaseIterable, PreferenceValue, Codable {
    case dawn, dusk, mist, graphite, paper, wallpaper
    /// One of the user's own, `Key.backdropPicture`.
    case picture
    case solid
}

/// The shape of a finished image on a backdrop, width to height.
public enum OutputRatio: String, CaseIterable, PreferenceValue, Codable {
    /// Whatever the image and the room around it come to.
    case free
    case square = "1:1"
    case fourThree = "4:3"
    case threeTwo = "3:2"
    case wide = "16:9"
    case portrait = "4:5"
    case tall = "9:16"

    /// Width divided by height.
    public var value: Double? {
        switch self {
        case .free: nil
        case .square: 1
        case .fourThree: 4.0 / 3
        case .threeTwo: 3.0 / 2
        case .wide: 16.0 / 9
        case .portrait: 4.0 / 5
        case .tall: 9.0 / 16
        }
    }
}

public enum ImageFormat: String, CaseIterable, PreferenceValue {
    case png, jpeg, heic, avif, webp, tiff, pdf

    public var fileExtension: String { self == .jpeg ? "jpg" : rawValue }
    public var hasQuality: Bool { [.jpeg, .heic, .avif, .webp].contains(self) }
    public var hasTransparency: Bool { self != .jpeg }
    /// Whether a file can say which places are brighter than white.
    public var holdsLight: Bool { [.heic, .jpeg].contains(self) }
}

/// What the user has said about something the app asks for only when it is needed.
public enum AskedPermission: String, CaseIterable, PreferenceValue, Codable { case unknown, granted, denied }

public enum CameraShape: String, CaseIterable, PreferenceValue { case circle, square }

/// Where the window of the camera rests in the recorded area.
public enum CameraCorner: String, CaseIterable, PreferenceValue { case topLeft, topRight, bottomLeft, bottomRight }

/// Which of the keys that are pressed a recording shows.
public enum ShownKeys: String, CaseIterable, PreferenceValue, Codable {
    case off
    /// Combinations with ⌘, ⌃ or ⌥ and function keys, but nothing that is typed.
    case shortcuts
    case all
}

public enum RecordFormat: String, CaseIterable, PreferenceValue {
    /// H.264, which plays everywhere.
    case mp4
    /// Half the size, for newer devices.
    case hevc
    case gif, webp, apng

    /// The same in every language.
    public var name: String {
        switch self {
        case .mp4: "MP4"
        case .hevc: "HEVC"
        case .gif: "GIF"
        case .webp: "WebP"
        case .apng: "APNG"
        }
    }

    public var movie: MovieJob.Format {
        switch self {
        case .mp4: .h264
        case .hevc: .hevc
        case .gif: .gif
        case .webp: .webp
        case .apng: .apng
        }
    }
}

/// Who translates what is on a picture.
public enum TranslationEngine: String, CaseIterable, PreferenceValue {
    /// The system, on this Mac.
    case system
    /// The system at once, and then a model elsewhere with the key of the user.
    case cloud
    /// The same with a model in another program on this Mac.
    case local
    /// The same with an assistant that the user has installed and signed in to.
    case assistant
}

/// How a translation begins to be shown.
public enum TranslationView: String, CaseIterable, PreferenceValue {
    /// In place of the original.
    case translation
    /// Next to the original.
    case both
}

public enum ImageScale: String, CaseIterable, PreferenceValue {
    /// As many pixels as the screen has.
    case native
    /// One pixel per point.
    case single
}

public enum ColorProfile: String, CaseIterable, PreferenceValue {
    /// Looks right in apps that ignore color profiles.
    case srgb
    /// Keeps the full gamut of the display.
    case display
}

public enum ColorFormat: String, CaseIterable, PreferenceValue {
    case hex, rgb, oklch
}

public enum ThumbnailSide: String, CaseIterable, PreferenceValue {
    case right, left
}
