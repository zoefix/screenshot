import AppKit
import Export
import ScreenshotCore
import ScreenshotKit
import Synchronization

/// The services of the app, with pictures made here. This needs no permission.
extension Diagnosis {
    func checkServices() async {
        await checkFormats()
        await checkLongCapture()
        await checkReading()
        await checkTranslation()
        checkKeys()
        checkAssistantsProgram()
        await checkDevices()
    }

    /// As the controls of a recording ask for them. The answers come from other threads, and what follows them has to be back in the main one: a
    /// compiler may leave that out, and only in an app like this one.
    private func checkDevices() async {
        let connection = ServiceConnection.recorder()
        defer { connection.close() }
        for _ in 0..<2 {
            _ = try? await connection.call { (service, answer: SingleAnswer<Data>) in service.permissions { answer.reply($0, nil) } }
            guard pthread_main_np() != 0 else { return problem("What follows an answer is in the wrong thread.") }
        }
        guard let devices = await RecorderAccess.devices() else { return problem("The recorder does not tell what is there.") }
        print("Devices: \(devices.cameras.count) cameras and \(devices.microphones.count) microphones.")
    }

    /// Starts it without an order, which it only complains about.
    private func checkAssistantsProgram() {
        do {
            let process = try AssistantProcess(AssistantChoice(.codex, model: "--"))
            let words = process.answers.readDataToEndOfFile()
            if words.isEmpty { print("Assistants: the program for them starts.") } else { problem("The program for the assistants says something.") }
        } catch {
            problem("The program for the assistants does not start: \(error)")
        }
    }

    /// Keeps something made up for a computer that does not exist.
    private func checkKeys() {
        let keys = ModelKeys(), access = ModelAccess(.custom, .chat, endpoint: "https://diagnosis.invalid/v1"), word = UUID().uuidString
        let isKept = keys.keep(word, for: access) && keys.hasKey(for: access) && keys.key(for: access) == word
        let isGone = keys.forget(access) && !keys.hasKey(for: access)
        if isKept, isGone { print("Keys: the keychain keeps them and forgets them.") } else { problem("The keychain does not \(isKept ? "forget" : "keep") a key.") }
    }

    /// The one in the preferences, with its key.
    func checkModel() async {
        guard let picture = page("Open the settings") else { return }
        let region = PixelRect(x: 0, y: 0, width: picture.width, height: picture.height)
        var plan = TranslationPlanner(preferences: .shared).plan(
            for: ImageContent(picture: picture, region: region, scale: 2, origin: .zero, display: CGMainDisplayID()), app: nil)
        guard case .used = plan.model else { return problem("No model takes part: \(plan.model)") }
        plan.job.onlyModel = true
        let source = plan.job.model.map { "\($0.host ?? "?"), \($0.model.id), \($0.protocol.rawValue)" } ?? plan.job.assistant?.assistant.name ?? "?"
        await translate(picture, plan.job, with: source)
    }

    func checkAssistants() async {
        guard let picture = page("Open the settings") else { return }
        for assistant in Assistant.allCases {
            let job = TranslateJob(
                region: CGRect(origin: .zero, size: picture.size), scale: 2, target: "zh-Hant", second: "en", assistant: AssistantChoice(assistant),
                onlyModel: true)
            await translate(picture, job, with: assistant.name)
        }
    }

    /// Through everything: the reader finds the text, somebody translates it, and the translation takes its place.
    private func translate(_ picture: Bitmap, _ job: TranslateJob, with source: String) async {
        let texts = Mutex<[String]>([]), start = ContinuousClock.now
        do {
            let outcome = try await TranslatorClient().translate(picture, job: job) { event in
                if case .lettered(_, let blocks) = event { texts.withLock { $0 += blocks.map(\.text) } }
            }
            let seconds = (ContinuousClock.now - start) / .milliseconds(1000)
            if let text = texts.withLock({ $0.last }), outcome.isRefined {
                print(String(format: "%@: “%@”, after %.1f seconds.", source, text, seconds))
            } else {
                print("\(source): \(outcome.modelProblem.map { "\($0)" } ?? "nothing")")
            }
        } catch {
            problem("\(source) failed: \(error)")
        }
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
        guard let picture = page(text) else { return }
        let start = ContinuousClock.now
        do {
            let result = try await ReaderClient().read(picture, job: ReadJob(region: CGRect(origin: .zero, size: picture.size), scale: 2))
            let seconds = (ContinuousClock.now - start) / .milliseconds(1000), seen = result.blocks.map(\.text).joined(separator: " ")
            if seen == text { print(String(format: "Reading text: right, after %.1f seconds.", seconds)) } else { problem("The text was read as “\(seen)”.") }
        } catch where Machine.isVirtual {
            print("Reading text: not possible in this virtual machine.")
        } catch {
            problem("Reading text failed: \(error)")
        }
    }

    /// From simplified to traditional Chinese, which needs neither a language of the system nor a network.
    private func checkTranslation() async {
        guard let picture = page("打开软件设置") else { return }
        let job = TranslateJob(region: CGRect(origin: .zero, size: picture.size), scale: 2, target: "zh-Hant", second: "en")
        let lettered = Mutex<[(Bitmap, LetteredBlock)]>([]), start = ContinuousClock.now
        do {
            let outcome = try await TranslatorClient().translate(picture, job: job) { event in
                guard case .lettered(let atlas, let blocks) = event else { return }
                lettered.withLock { $0 += blocks.map { (atlas, $0) } }
            }
            let seconds = (ContinuousClock.now - start) / .milliseconds(1000)
            guard let (atlas, block) = lettered.withLock({ $0.last }), outcome.problem == nil else {
                return problem("Nothing was translated: \(outcome.problem.map { "\($0)" } ?? "no block").")
            }
            let isInPlace = block.area.intersects(CGRect(x: 60, y: 40, width: 400, height: 120)) && atlas.width > 1 && atlas.height > 1
            guard block.text == "開啟軟體設定", isInPlace else { return problem("The translation is “\(block.text)” at \(block.area).") }
            print(String(format: "Translating: right, after %.1f seconds.", seconds))
        } catch where Machine.isVirtual {
            print("Translating: not possible in this virtual machine.")
        } catch {
            problem("Translating failed: \(error)")
        }
    }

    /// Black text on white.
    private func page(_ text: String) -> Bitmap? {
        guard let picture = picture(width: 800, height: 200, { _, _ in 0xFFFFFF }) else { return nil }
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
        return picture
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
