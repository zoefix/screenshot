import Foundation
import ImageIO
import MovieKit
import UniformTypeIdentifiers

/// A small picture that stands for a movie, so that the app can show it without loading what plays movies.
enum Poster {
    private static let size = CGSize(width: 640, height: 640)

    static func of(_ movie: URL) async -> Data? {
        guard let picture = try? await MovieExporter.picture(of: movie, fitting: size) else { return nil }
        let data = NSMutableData()
        guard let destination = CGImageDestinationCreateWithData(data, UTType.jpeg.identifier as CFString, 1, nil) else { return nil }
        CGImageDestinationAddImage(destination, picture, [kCGImageDestinationLossyCompressionQuality: 0.8] as CFDictionary)
        return CGImageDestinationFinalize(destination) ? data as Data : nil
    }
}
