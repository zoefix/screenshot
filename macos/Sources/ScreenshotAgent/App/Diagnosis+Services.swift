import AppKit
import Export
import ScreenshotKit

/// The services of the app, with pictures made here. This needs no permission.
extension Diagnosis {
    func checkServices() async {
        await checkFormats()
        await checkLongCapture()
        await checkReading()
    }

    /// Writes a picture in every format and opens it again.
    private func checkFormats() async {
        guard let picture = picture(width: 640, height: 400, { x, y in (UInt32(x * 255 / 640) << 16) | (UInt32(y * 255 / 400) << 8) }) else { return }
        var sizes: [String] = []
        for format in ImageFormat.allCases where format != .png {
            do {
                let data = try await EncoderClient().encode(picture, job: job(format, picture))
                if format != .pdf {
                    let copy = try await ImageDecoder.decode(data).0
                    guard copy.width == picture.width, copy.height == picture.height else {
                        problem("The \(format.rawValue) file has \(copy.width) × \(copy.height) pixels.")
                        continue
                    }
                }
                sizes.append("\(format.rawValue) \(data.count / 1024) KB")
            } catch {
                problem("\(format.rawValue) failed: \(error)")
            }
        }
        if !sizes.isEmpty { print("Formats: \(sizes.joined(separator: ", ")).") }
    }

    /// Scrolls over a page whose rows are all different.
    private func checkLongCapture() async {
        let row: @Sendable (Int) -> UInt32 = { UInt32(truncatingIfNeeded: $0 &* 0x9E3779B1) >> 8 }
        do {
            let client = try await StitchClient(job: StitchJob(width: 400, height: 300, isHorizontal: false, scale: 2))
            defer { client.cancel() }
            var length = 0
            for position in [0, 90, 230, 350] {
                guard let part = picture(width: 400, height: 300, { _, y in row(position + y) }) else { return }
                length = try await client.add(part).length
            }
            let look = ExportLook(
                cornerRadius: 0, shadowSigma: 0, shadowOffsetY: 0, shadowOpacity: 0, paddingTop: 0, paddingLeft: 0, paddingBottom: 0,
                paddingRight: 0, stops: [], gradientAngle: 0)
            let file = EncodeJob(format: .png, quality: 1, pixelsPerPoint: 2, colorProfile: nil)
            let data = try await client.finish(StitchExport(look: look, file: file, isReduced: false), backdrop: nil)
            let long = try await ImageDecoder.decode(data).0
            let isRight = long.height == 650 && (0..<650).allSatisfy { y in
                long.color(x: 200, y: y).map { RGB(red: $0.red, green: $0.green, blue: $0.blue).value } == row(y)
            }
            if isRight { print("Long capture: every row is in its place.") } else { problem("The long capture is wrong. It has \(length) rows of 650.") }
        } catch {
            problem("The long capture failed: \(error)")
        }
    }

    /// The first time after an installation the system prepares its models, which takes up to a minute.
    private func checkReading() async {
        let text = "Screenshot 2026"
        guard let picture = picture(width: 800, height: 200, { _, _ in 0xFFFFFF }) else { return }
        picture.write { bytes, stride in
            guard let context = CGContext(
                data: bytes, width: picture.width, height: picture.height, bitsPerComponent: 8, bytesPerRow: stride, space: picture.colorSpace,
                bitmapInfo: Bitmap.info.rawValue) else { return }
            NSGraphicsContext.saveGraphicsState()
            NSGraphicsContext.current = NSGraphicsContext(cgContext: context, flipped: false)
            NSAttributedString(string: text, attributes: [.font: NSFont.systemFont(ofSize: 56), .foregroundColor: NSColor.black])
                .draw(at: CGPoint(x: 60, y: 60))
            NSGraphicsContext.restoreGraphicsState()
        }
        let start = ContinuousClock.now
        do {
            let result = try await ReaderClient().read(picture, job: ReadJob(region: CGRect(x: 0, y: 0, width: 800, height: 200), scale: 2))
            let seconds = (ContinuousClock.now - start) / .milliseconds(1000), seen = result.blocks.map(\.text).joined(separator: " ")
            if seen == text { print(String(format: "Reading text: right, after %.1f seconds.", seconds)) } else { problem("The text was read as “\(seen)”.") }
        } catch where Machine.isVirtual {
            print("Reading text: not possible in this virtual machine.")
        } catch {
            problem("Reading text failed: \(error)")
        }
    }

    private func job(_ format: ImageFormat, _ picture: Bitmap) -> EncodeJob {
        EncodeJob(format: format, quality: 0.8, pixelsPerPoint: 2, colorProfile: picture.colorSpace.copyICCData() as Data?)
    }

    /// `color` tells 0xRRGGBB for every pixel.
    private func picture(width: Int, height: Int, _ color: (Int, Int) -> UInt32) -> Bitmap? {
        guard let space = CGColorSpace(name: CGColorSpace.sRGB), let picture = Bitmap(width: width, height: height, colorSpace: space) else {
            problem("There is no memory for a picture.")
            return nil
        }
        picture.write { bytes, stride in
            for y in 0..<height {
                for x in 0..<width { bytes.storeBytes(of: 0xFF00_0000 | color(x, y), toByteOffset: y * stride + x * 4, as: UInt32.self) }
            }
        }
        return picture
    }
}
