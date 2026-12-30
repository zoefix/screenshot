import AppKit
import AVFoundation
import MovieKit
import ScreenshotKit
import SwiftUI
@testable import StudioUI

/// Writes pictures of the window of a movie, with a recording that was never made.
final class MovieCheck {
    private static let size = CGSize(width: 1440, height: 900)
    private let studio: Studio
    private let save: (NSWindow, String) async throws -> Void

    init(_ studio: Studio, save: @escaping (NSWindow, String) async throws -> Void) {
        self.studio = studio
        self.save = save
    }

    func run(_ suffix: String) async throws {
        let file = FileManager.default.temporaryDirectory.appending(path: "Screenshot \(getpid()).mp4")
        defer { try? FileManager.default.removeItem(at: file) }
        try await write(to: file)
        try await window(file, "v1-movie" + suffix) { model in
            model.setStart(0.6)
            model.setEnd(2.2)
        }
        try await window(file, "v2-crop" + suffix) { model in
            model.beginCropping()
            model.crop?.choose(.square)
        }
        try await window(file, "v3-backdrop" + suffix) { $0.style = .backdrop }
        try await window(file, "v4-transparent" + suffix) { model in
            model.job.format = .mov
            model.job.crop = CGRect(x: 260, y: 100, width: 920, height: 640)
            model.style = .transparent
        }
        try await window(file, "v5-gif" + suffix) { $0.job.format = .gif }
    }

    private func window(_ file: URL, _ name: String, _ change: (MovieModel) -> Void) async throws {
        let model = MovieModel(file, preferences: studio.preferences.store)
        let content = MovieView(model: model).environment(studio).environment(\.locale, Locale(identifier: Localization.current)).environment(\.controlActiveState, .key)
        let window = MovieWindow(model, content, beside: nil)
        window.setContentSize(MovieView.size)
        await model.load()
        change(model)
        model.seek(to: 1)
        while model.estimate == nil { try await Task.sleep(for: .milliseconds(50)) }
        try await save(window, name)
        model.close()
    }

    /// Three seconds of a window with a bar that moves.
    private func write(to file: URL) async throws {
        try? FileManager.default.removeItem(at: file)
        let format = VideoFormat(width: Int(Self.size.width), height: Int(Self.size.height), framesPerSecond: 10, codec: .h264)
        let writer = try AVAssetWriter(outputURL: file, fileType: .mp4)
        let input = AVAssetWriterInput(mediaType: .video, outputSettings: format.settings)
        let receiver = writer.inputPixelBufferReceiver(for: input, pixelBufferAttributes: nil)
        try writer.start()
        writer.startSession(atSourceTime: .zero)
        for index in 0..<30 {
            nonisolated(unsafe) let picture = try picture(Double(index) / 30)
            try await receiver.append(CVReadOnlyPixelBuffer(unsafeBuffer: picture), with: CMTime(value: Int64(index), timescale: 10))
        }
        receiver.finish()
        writer.endSession(atSourceTime: CMTime(value: 30, timescale: 10))
        await writer.finishWriting()
    }

    private func picture(_ progress: Double) throws -> CVPixelBuffer {
        var made: CVPixelBuffer?
        let attributes = [kCVPixelBufferIOSurfacePropertiesKey: [:] as CFDictionary] as CFDictionary
        CVPixelBufferCreate(nil, Int(Self.size.width), Int(Self.size.height), kCVPixelFormatType_32BGRA, attributes, &made)
        guard let picture = made else { throw MovieError.failed }
        CVPixelBufferLockBaseAddress(picture, [])
        defer { CVPixelBufferUnlockBaseAddress(picture, []) }
        guard let context = CGContext(
            data: CVPixelBufferGetBaseAddress(picture), width: Int(Self.size.width), height: Int(Self.size.height), bitsPerComponent: 8,
            bytesPerRow: CVPixelBufferGetBytesPerRow(picture), space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: Bitmap.info.rawValue)
        else { throw MovieError.failed }
        context.translateBy(x: 0, y: Self.size.height)
        context.scaleBy(x: 1, y: -1)
        NSGraphicsContext.saveGraphicsState()
        defer { NSGraphicsContext.restoreGraphicsState() }
        NSGraphicsContext.current = NSGraphicsContext(cgContext: context, flipped: true)
        StageScene.draw(in: CGRect(origin: .zero, size: Self.size), window: CGRect(x: 240, y: 90, width: 960, height: 680))
        NSColor.controlAccentColor.setFill()
        NSBezierPath(roundedRect: CGRect(x: 300, y: 700, width: 840 * progress, height: 8), xRadius: 4, yRadius: 4).fill()
        return picture
    }
}
