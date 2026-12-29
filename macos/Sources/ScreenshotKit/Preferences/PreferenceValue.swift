import Foundation

/// A type that can live in the preferences database. Unreadable values fall back to the key's default.
public protocol PreferenceValue: Sendable, Equatable {
    static func read(_ object: Any) -> Self?
    /// `nil` removes the entry.
    var stored: Any? { get }
}

extension Bool: PreferenceValue {
    public static func read(_ object: Any) -> Bool? { (object as? NSNumber)?.boolValue }
    public var stored: Any? { self }
}

extension Int: PreferenceValue {
    public static func read(_ object: Any) -> Int? { (object as? NSNumber)?.intValue }
    public var stored: Any? { self }
}

extension Double: PreferenceValue {
    public static func read(_ object: Any) -> Double? { (object as? NSNumber)?.doubleValue }
    public var stored: Any? { self }
}

extension String: PreferenceValue {
    public static func read(_ object: Any) -> String? { object as? String }
    public var stored: Any? { self }
}

extension Optional: PreferenceValue where Wrapped: PreferenceValue {
    public static func read(_ object: Any) -> Self? {
        // An empty string records "cleared by the user", which is different from "never set".
        if let text = object as? String, text.isEmpty { return .some(nil) }
        return Wrapped.read(object).map { .some($0) }
    }

    public var stored: Any? { self?.stored ?? "" }
}

extension PreferenceValue where Self: RawRepresentable, RawValue == String {
    public static func read(_ object: Any) -> Self? { (object as? String).flatMap(Self.init(rawValue:)) }
    public var stored: Any? { rawValue }
}
