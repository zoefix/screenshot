import CoreGraphics
import Foundation
import ImageIO
import IOSurface
import ScreenshotKit
import Testing
@testable import EncoderKit

/// The service without XPC: one session is what one connection talks to.
@Suite struct LongCaptureTests {
    private static let width = 90, height = 160
    private let session = EncoderSession()
    private let job = StitchJob(width: Self.width, height: Self.height, isHorizontal: false, scale: 2)

    /// Lines of two pixels in colors that never come twice.
    private let page = Pixels(width: Self.width, height: 600) { _, y in
        let color = (UInt32(y / 2) &* 0x9E37_79B1) >> 8
        return 0xFF00_0000 | color
    }

    private let plain = ExportLook(
        cornerRadius: 0, shadowSigma: 0, shadowOffsetY: 0, shadowOpacity: 0, paddingTop: 0, paddingLeft: 0,
        paddingBottom: 0, paddingRight: 0, stops: [], gradientAngle: 0)

    /// Round corners and a shadow in ten points of room.
    private let finished = ExportLook(
        cornerRadius: 8, shadowSigma: 3, shadowOffsetY: 2, shadowOpacity: 0.5, paddingTop: 10, paddingLeft: 10,
        paddingBottom: 10, paddingRight: 10, stops: [], gradientAngle: 0)

    private func export(_ look: ExportLook, _ format: ImageFormat = .png, isReduced: Bool = false) -> StitchExport {
        let file = EncodeJob(format: format, quality: 0.9, pixelsPerPoint: isReduced ? 1 : 2, colorProfile: nil)
        return StitchExport(look: look, file: file, isReduced: isReduced)
    }

    /// Scrolls through the first 280 lines of the page.
    private func scroll() async throws {
        try await session.begin(job)
        for position in [0, 50, 120] {
            let progress = try await session.add(page.rows(position..<position + Self.height))
            #expect(progress == StitchProgress(result: .appended, length: position + Self.height, position: position))
        }
    }

    @Test func putsPicturesTogetherAndFinishesMoreThanOnce() async throws {
        try await scroll()
        let again = try await session.add(page.rows(50..<50 + Self.height))
        #expect(again == StitchProgress(result: .unchanged, length: 280, position: 50))

        // First the pixels as they are, for the history, then the image with its look.
        let pixels = try await Pixels(file: session.finish(export(plain)))
        #expect(pixels == page.rows(0..<280))
        let image = try await Pixels(file: session.finish(export(finished)))
        #expect(image.width == Self.width + 40 && image.height == 280 + 40)
        #expect(image[0, 0] >> 24 < 20 && image[20 + 45, 20 + 140] == page[45, 140])
        let last = try await Pixels(file: session.finish(export(plain)))
        #expect(last == pixels)

        let late = await session.reason { try await $0.add(page.rows(160..<160 + Self.height)) }
        #expect(late != nil, "nothing comes after the end")
        #expect(await session.preview(CGSize(width: 100, height: 100)) != nil)
    }

    @Test(arguments: [ImageFormat.jpeg, .heic, .avif, .webp, .tiff])
    func writesEveryFormat(format: ImageFormat) async throws {
        try await scroll()
        let image = try await Pixels(file: session.finish(export(finished, format)))
        #expect(image.width == Self.width + 40 && image.height == 280 + 40)
        // What has no transparency gets white paper.
        #expect(format.hasTransparency ? image[0, 0] >> 24 < 20 : largestDifference(image[0, 0], 0xFFFF_FFFF) < 24)
    }

    @Test func aPDFHasTheSizeInPoints() async throws {
        try await scroll()
        let file = try await session.finish(export(plain, .pdf))
        let provider = try #require(CGDataProvider(data: file as CFData))
        let page = try #require(CGPDFDocument(provider)?.page(at: 1))
        #expect(page.getBoxRect(.mediaBox).size == CGSize(width: 45, height: 140))
    }

    @Test func onePixelPerPointWhenAskedFor() async throws {
        try await scroll()
        let file = try await session.finish(export(plain, isReduced: true))
        let image = try Pixels(file: file)
        #expect(image.width == 45 && image.height == 140)
        let look = try await Pixels(file: session.finish(export(finished, isReduced: true)))
        #expect(look.width == 45 + 20 && look.height == 140 + 20)
        #expect(look[10 + 22, 10 + 70] == image[22, 70])
    }

    @Test func aBackdropLiesBehindTheImage() async throws {
        try await scroll()
        let backdrop = Pixels(width: 20, height: 30) { _, _ in 0xFF10_2030 }
        let image = try await Pixels(file: session.finish(export(finished), backdrop: backdrop.surface))
        #expect(image[0, 0] == 0xFF10_2030 && image[20 + 45, 20 + 140] == page[45, 140])
    }

    /// Only the service knows how long the image is in the end.
    @Test func theRatioAndTheLineOfTextFollowTheLengthOfTheImage() async throws {
        try await scroll()
        var look = ExportLook(
            cornerRadius: 0, shadowSigma: 0, shadowOffsetY: 0, shadowOpacity: 0, paddingTop: 30, paddingLeft: 30, paddingBottom: 30,
            paddingRight: 30, stops: [ExportLook.Stop(position: 0, color: RGB(hex: 0xF0F0F0))], gradientAngle: 0, ratio: 1)
        let plain = try await Pixels(file: session.finish(export(look)))
        #expect(plain.width == 400 && plain.height == 400, "210 × 400 without a ratio")
        #expect(plain[154, 60] == 0xFFF0_F0F0 && plain[155, 60] == page[0, 0])
        #expect(plain[244, 339] == page[89, 279] && plain[245, 339] == 0xFFF0_F0F0)

        look.watermark = "Aurora"
        let marked = try await Pixels(file: session.finish(export(look)))
        let changed = plain.values.indices.filter { plain.values[$0] != marked.values[$0] }.map { $0 / 400 }
        #expect(marked.height == 400 && changed.count > 50 && (changed.first ?? 0) >= 340)
        // Half as many pixels, and still in its place.
        let reduced = try await Pixels(file: session.finish(export(look, isReduced: true)))
        #expect((199...201).contains(reduced.width) && reduced.height == 200)
        #expect(reduced.rows(170..<200).values.contains { $0 != 0xFFF0_F0F0 })
    }

    @Test func thePreviewFits() async throws {
        try await scroll()
        let surface = try #require(await session.preview(CGSize(width: 60, height: 70)))
        #expect(surface.width == 22 && surface.height == 70)
    }

    @Test func refusesWhatIsOutOfOrder() async throws {
        let first = page.rows(0..<Self.height)
        #expect(await session.reason { try await $0.add(first) } != nil)
        #expect(await session.reason { try await $0.finish(export(plain)) } != nil)
        #expect(await session.preview(CGSize(width: 60, height: 70)) == nil)
        try await session.begin(job)
        #expect(await session.reason { try await $0.begin(job) } != nil, "one at a time")
        #expect(await session.reason { try await $0.finish(export(plain)) } != nil, "there is no picture yet")

        let ended = EncoderSession()
        try await ended.begin(job)
        ended.end()
        #expect(await ended.reason { try await $0.add(first) } != nil)
    }

    @Test func refusesNonsense() async throws {
        let sizes: [(Int, Int, Double)] = [(0, 100, 2), (100, -5, 2), (.max, 100, 2), (100, 100, 0)]
        for (width, height, scale) in sizes {
            let job = StitchJob(width: width, height: height, isHorizontal: false, scale: scale)
            #expect(await session.reason { try await $0.begin(job) } != nil)
        }
        let rubbish = await withCheckedContinuation { reply in
            session.beginStitching(Data("{}".utf8)) { reply.resume(returning: $0) }
        }
        #expect(rubbish == "badInput")

        try await scroll()
        #expect(await session.reason { try await $0.add(page.rows(0..<100)) } != nil, "of another size")
        var look = finished
        look.shadowOpacity = 7
        let strange = export(look)
        #expect(await session.reason { try await $0.finish(strange) } != nil)
        let file = EncodeJob(format: .png, quality: 1, pixelsPerPoint: 1, colorProfile: Data([1, 2, 3]))
        let garish = StitchExport(look: plain, file: file, isReduced: false)
        #expect(await session.reason { try await $0.finish(garish) } == "badProfile")
    }
}

private struct Refusal: Error { var reason: String }

private extension EncoderSession {
    func begin(_ job: StitchJob) async throws {
        let description = try JSONEncoder().encode(job)
        let reason = await withCheckedContinuation { reply in
            beginStitching(description) { reply.resume(returning: $0) }
        }
        if let reason { throw Refusal(reason: reason) }
    }

    func add(_ picture: Pixels) async throws -> StitchProgress {
        let surface = picture.surface
        let data = try await answer { addToStitching(surface, reply: $0) }
        return try JSONDecoder().decode(StitchProgress.self, from: data)
    }

    func finish(_ export: StitchExport, backdrop: IOSurface? = nil) async throws -> Data {
        let description = try JSONEncoder().encode(export)
        return try await answer { finishStitching(description, backdrop: backdrop, reply: $0) }
    }

    func preview(_ size: CGSize) async -> IOSurface? {
        await withCheckedContinuation { reply in previewStitching(size: size) { reply.resume(returning: $0) } }
    }

    /// Why something does not work, or nil if it does.
    func reason<Answer>(_ request: (EncoderSession) async throws -> Answer) async -> String? {
        do {
            _ = try await request(self)
            return nil
        } catch {
            return (error as? Refusal)?.reason ?? String(describing: error)
        }
    }

    private func answer(_ request: (@escaping @Sendable (Data?, String?) -> Void) -> Void) async throws -> Data {
        try await withCheckedThrowingContinuation { continuation in
            request { data, reason in
                if let data {
                    continuation.resume(returning: data)
                } else {
                    continuation.resume(throwing: Refusal(reason: reason ?? "no reason"))
                }
            }
        }
    }
}
