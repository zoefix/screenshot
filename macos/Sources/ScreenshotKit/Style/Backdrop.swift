import Foundation

/// What lies behind an image in the backdrop style.
public enum Backdrop: Codable, Sendable, Equatable {
    case gradient([Stop], angle: Double)
    /// The desktop picture of the screen the image was taken on.
    case wallpaper
    /// The one with this identifier in `BackdropPictures`.
    case picture(String)

    /// Takes the place of a picture that cannot be read.
    public static let missing = RGB(hex: 0x3A3D46)

    public struct Stop: Codable, Sendable, Equatable {
        public var position: Double
        public var color: RGB

        public init(_ position: Double, _ color: RGB) {
            self.position = position
            self.color = color
        }
    }

    public init(_ choice: BackdropChoice, solid: String, picture: String = "") {
        self = switch choice {
        case .dawn: Self.blend(0x8CA8FA, 0xC7A8F5, 0xFFC2B3)
        case .dusk: Self.blend(0x2B2B5F, 0x6C468E, 0xE37A6C)
        case .mist: Self.blend(0xCDE6EC, 0xBAD5EA, 0xDCE1F5)
        case .graphite: Self.blend(0x2B2D34, 0x3A3D46, 0x4B4F5A)
        case .paper: Self.blend(0xFAF8F4, 0xF4F1EB, 0xECE8E0)
        case .wallpaper: .wallpaper
        case .picture: .picture(picture)
        case .solid: .gradient([Stop(0, RGB(hex: solid) ?? RGB(hex: 0xE8ECF4))], angle: 0)
        }
    }

    /// It comes from a file, which may be gone.
    public var isPicture: Bool {
        switch self {
        case .wallpaper, .picture: true
        case .gradient: false
        }
    }

    private static func blend(_ first: UInt32, _ middle: UInt32, _ last: UInt32) -> Backdrop {
        .gradient([Stop(0, RGB(hex: first)), Stop(0.52, RGB(hex: middle)), Stop(1, RGB(hex: last))], angle: 40)
    }
}

public struct RGB: Codable, Sendable, Equatable, Hashable {
    public var red: UInt8
    public var green: UInt8
    public var blue: UInt8

    public init(red: UInt8, green: UInt8, blue: UInt8) {
        self.red = red
        self.green = green
        self.blue = blue
    }

    public init(hex value: UInt32) {
        self.init(red: UInt8(value >> 16 & 0xFF), green: UInt8(value >> 8 & 0xFF), blue: UInt8(value & 0xFF))
    }

    /// `#RRGGBB`, the leading `#` being optional.
    public init?(hex text: String) {
        let digits = text.hasPrefix("#") ? text.dropFirst() : text[...]
        guard digits.count == 6, let value = UInt32(digits, radix: 16) else { return nil }
        self.init(hex: value)
    }

    public var hex: String { String(format: "#%02X%02X%02X", red, green, blue) }
    /// 0xRRGGBB
    public var value: UInt32 { UInt32(red) << 16 | UInt32(green) << 8 | UInt32(blue) }
}
