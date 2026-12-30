import AppKit
import Export
import ScreenshotCore
import ScreenshotKit
import Testing
@testable import ScreenshotAgent

private nonisolated struct NoReader: TextReading {
    func read(_ bitmap: Bitmap, job: ReadJob) async throws -> ReadResult { ReadResult() }
}

/// From everywhere into a translation, and from there into the history.
@Suite(.serialized) struct TranslationRoutesTests {
    private let settings = TemporaryPreferences()
    private let folder = TemporaryFolder()
    private let pasteboard = NSPasteboard.withUniqueName()
    private let store: CaptureStore
    private let history: HistoryKeeper
    private let desk: TranslationDesk
    private let routes: TranslationRoutes

    init() {
        let preferences = settings.preferences, frame = CGRect(x: 0, y: 0, width: 1440, height: 900)
        preferences[Key.showThumbnail] = false
        let store = CaptureStore(root: folder.url.appending(path: "History"))
        let reader = HistoryReader(store: store, reader: NoReader(), decode: { _ in solidPicture(2, 2, 0) }, hasPower: { false })
        let delivery = ImageDelivery(
            preferences: preferences, encoder: FailingEncoder(), thumbnails: ThumbnailStack(preferences: preferences), pasteboard: pasteboard,
            recent: RecentFiles(root: folder.url.appending(path: "Recent")))
        let client = FakeTranslator { _, _, tell in
            tell(.page(TranslationSample.page()))
            tell(TranslationSample.words())
            return TranslationOutcome()
        }
        let display = TranslationScreen(frame: frame, usable: frame, free: frame)
        self.store = store
        history = HistoryKeeper(preferences: preferences, store: store, reader: reader)
        desk = TranslationDesk(
            preferences: preferences, planner: FakePlanner(), client: client, pasteboard: pasteboard,
            environment: TranslationEnvironment(screen: { _ in display }, pointer: { .zero }, present: { _, _ in }, focus: { _ in }))
        routes = TranslationRoutes(desk, delivery: delivery, history: history, store: store, pins: PinBoard(reader: NoReader())) { _ in }
    }

    private func controller(_ status: TranslationStatus = .done(nil)) async throws -> TranslationController {
        #expect(await eventually { desk.current?.translation.status == status })
        return try #require(desk.current)
    }

    @Test func aTranslatedImageIsKeptOnce() async throws {
        defer { pasteboard.releaseGlobally() }
        routes.open(TranslationSample.content())
        let controller = try await controller()
        #expect(controller.details.kind == .imported && controller.apps.isEmpty)
        controller.perform(.copyPicture)
        #expect(await eventually { pasteboard.data(forType: .png) != nil && store.entries().count == 1 })
        pasteboard.clearContents()
        controller.perform(.copyPicture)
        #expect(await eventually { pasteboard.data(forType: .png) != nil })
        #expect(store.entries().count == 1)
        controller.close(isAnimated: false)
    }

    @Test func captureFromTheHistory() async throws {
        defer { pasteboard.releaseGlobally() }
        let id = history.keep(TranslationSample.content(), marks: nil, style: .plain, kind: .window, appName: nil, bundleID: nil, apps: [])
        routes.open(id)
        let controller = try await controller()
        #expect(controller.details.kind == .window && controller.details.style == .plain)
        #expect(controller.translation.content.region.width == 200)
        controller.close(isAnimated: false)
    }

    /// The history still knows who was next to the app in the middle, for the thumbnail as well as days later.
    @Test func everyAppInAnOldCaptureCounts() async throws {
        defer { pasteboard.releaseGlobally() }
        let id = history.keep(
            TranslationSample.content(), marks: nil, style: .plain, kind: .display, appName: "Notes", bundleID: "com.example.notes",
            apps: ["com.example.notes", FakePlanner.secretApp])
        let entry = try #require(await history.stored(id))
        #expect(entry.apps == ["com.example.notes", FakePlanner.secretApp])
        try routes.open(try await StoredCapture.load(entry, in: store), at: CGRect(x: 10, y: 10, width: 100, height: 60))
        try await controller(.notice(.excluded)).close(isAnimated: false)
        #expect(await eventually { desk.current == nil })
        routes.open(id)
        try await controller(.notice(.excluded)).close(isAnimated: false)
    }

    /// One app in the area that is nobody's business is enough, even if it is not the one in the middle.
    @Test func everyAppInTheAreaCounts() async throws {
        defer { pasteboard.releaseGlobally() }
        let area = CGRect(x: 20, y: 20, width: 100, height: 50)
        let frames = try await FakeSource().capture([FakeSource.left], options: CaptureOptions())
        let selection = Selection(
            rect: area, frames: frames, displays: [FakeSource.left], style: .plain, action: .translate, appName: "Notes",
            bundleID: "com.example.notes", apps: ["com.example.notes", FakePlanner.secretApp])
        routes.open(selection, ContentLoader(source: FakeSource(), options: CaptureOptions()))
        let controller = try await controller(.notice(.excluded))
        #expect(controller.place == area && controller.details.appName == "Notes")
        controller.close(isAnimated: false)
    }

    /// It is in front of the window that was chosen, and so only in the picture if that window has gone.
    @Test func aSecretAppInFrontOfAWindowCountsWhereItCanBeSeen() async throws {
        defer { pasteboard.releaseGlobally() }
        let frames = try await FakeSource().capture([FakeSource.left], options: CaptureOptions())
        let selection = Selection(
            rect: FakeSource.window.frame, window: FakeSource.window, frames: frames, displays: [FakeSource.left], style: .plain,
            action: .translate, appName: "Notes", bundleID: "com.example.notes", apps: ["com.example.notes", FakePlanner.secretApp])
        let shot = WindowShot(picture: solidPicture(400, 300, 0xFFFF_FFFF), scale: 2)
        routes.open(selection, ContentLoader(source: FakeSource(windowShot: shot), options: CaptureOptions()))
        let alone = try await controller()
        #expect(alone.apps == ["com.example.notes"])
        alone.close(isAnimated: false)
        routes.open(selection, ContentLoader(source: FakeSource(), options: CaptureOptions()))
        try await controller(.notice(.excluded)).close(isAnimated: false)
    }
}
