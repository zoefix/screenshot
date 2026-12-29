import CScreenshotCore
import Foundation

/// Borrowed pixels: BGRA, 8 bits per channel, premultiplied, top row first. Valid only while the owner keeps them.
public struct PixelImage: @unchecked Sendable {
    public let data: UnsafeRawPointer
    public let width: Int
    public let height: Int
    public let stride: Int

    public init(data: UnsafeRawPointer, width: Int, height: Int, stride: Int) {
        self.data = data
        self.width = width
        self.height = height
        self.stride = stride
    }
}

public struct PixelRect: Hashable, Sendable {
    public var x: Int
    public var y: Int
    public var width: Int
    public var height: Int

    public init(x: Int, y: Int, width: Int, height: Int) {
        self.x = x
        self.y = y
        self.width = width
        self.height = height
    }
}

public enum CoreError: Error, Equatable {
    case invalidArgument
    case encodingFailed
    case panicked
}
