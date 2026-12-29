import ScreenshotCore
import Testing

@Suite struct ElementMapTests {
    private let everything = PixelRect(x: 0, y: 0, width: 400, height: 300)
    private let card = PixelRect(x: 60, y: 60, width: 280, height: 180)
    private let button = PixelRect(x: 100, y: 180, width: 100, height: 30)

    /// A card with a button on it, on a white screen.
    private var screen: Bitmap {
        var screen = Bitmap(width: 400, height: 300, color: [255, 255, 255, 255])
        screen.fill(card, [240, 240, 240, 255])
        screen.fill(button, [255, 122, 0, 255])
        return screen
    }

    @Test func findsBoxesInsideEachOther() throws {
        let map = try screen.read { try ElementMap(screen: $0, scale: 1) }
        #expect(map.elements(atX: 150, y: 195, within: everything) == [button, card])
        #expect(map.elements(atX: 300, y: 100, within: everything) == [card])
        #expect(map.elements(atX: 5, y: 5, within: everything).isEmpty)
    }

    @Test func staysInsideTheBounds() throws {
        let map = try screen.read { try ElementMap(screen: $0, scale: 1) }
        #expect(map.elements(atX: 150, y: 195, within: card) == [button])
        #expect(map.elements(atX: 150, y: 195, within: PixelRect(x: 0, y: 0, width: 90, height: 90)).isEmpty)
        let nowhere = PixelRect(x: .min, y: .min, width: .max, height: .max)
        #expect(map.elements(atX: .max, y: .min, within: nowhere).isEmpty)
    }

    @Test func manyThreadsMayAskAtOnce() async throws {
        let map = try screen.read { try ElementMap(screen: $0, scale: 1) }
        await withTaskGroup(of: [PixelRect].self) { group in
            for _ in 0..<50 {
                group.addTask { map.elements(atX: 150, y: 195, within: everything) }
            }
            for await boxes in group { #expect(boxes == [button, card]) }
        }
    }

    @Test func refusesAnImpossibleScale() {
        for scale in [0.0, -1, 100, .nan] {
            #expect(throws: CoreError.invalidArgument) { try screen.read { try ElementMap(screen: $0, scale: scale) } }
        }
    }
}
