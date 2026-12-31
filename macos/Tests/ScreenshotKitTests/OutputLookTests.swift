import CoreGraphics
import Foundation
import ScreenshotCore
import Testing
@testable import ScreenshotKit

@Suite struct OutputLookTests {
    private let temporary = TemporaryPreferences()
    private var preferences: Preferences { temporary.store }

    /// What the core makes of an image of so many pixels.
    private func canvas(_ look: OutputLook, _ width: Int, _ height: Int, scale: Double) throws -> (width: Int, height: Int) {
        try PixelCore.size(contentWidth: width, contentHeight: height, look: Look(look, around: (width, height), scale: scale))
    }

    @Test(arguments: OutputRatio.allCases) func theFinishedImageHasTheRatio(ratio: OutputRatio) throws {
        let free = OutputLook(padding: .init(all: 56)), look = OutputLook(padding: .init(all: 56), ratio: ratio.value)
        let images: [(Int, Int, Double)] = [
            (960, 540, 2), (540, 960, 2), (1, 1, 1), (333, 4001, 2), (2879, 101, 1.5), (5120, 2880, 2), (77, 50, 0.31),
        ]
        for (width, height, scale) in images {
            let before = try canvas(free, width, height, scale: scale), after = try canvas(look, width, height, scale: scale)
            #expect(after.width >= before.width && after.height >= before.height, "nothing is cut off")
            #expect(after.width == before.width || after.height == before.height, "it grows in one direction only")
            guard let value = ratio.value else {
                #expect(after == before)
                continue
            }
            let wide = Double(after.width), high = Double(after.height)
            #expect(min(abs(wide - high * value), abs(high - wide / value)) <= 1, "\(width) × \(height) became \(after)")
        }
    }

    @Test func theImageStaysInTheMiddle() {
        let look = OutputLook(padding: .init(all: 56), ratio: 1)
        let wide = look.padding(around: CGSize(width: 480, height: 271), scale: 2)
        let high = look.padding(around: CGSize(width: 271, height: 480), scale: 2)
        #expect(wide.left == 56 && wide.right == 56 && wide.top == wide.bottom && wide.top > 56)
        #expect(high.top == 56 && high.bottom == 56 && high.left == high.right && high.left > 56)
    }

    /// Otherwise a preview would show something else than the file.
    @Test(arguments: [0.05, 0.4, 1, 2, 3]) func aVeryLongImageKeepsItsShapeAtAnyScale(scale: Double) {
        let look = OutputLook(padding: .init(all: 56), ratio: 16.0 / 9)
        #expect(look.padding(around: CGSize(width: 1200, height: 9000), scale: scale) == look.padding)
        #expect(look.padding(around: CGSize(width: 1200, height: 4000), scale: scale) != look.padding)
    }

    @Test(arguments: [Double.nan, .infinity, 0, -1]) func nonsenseIsNoRatio(ratio: Double) {
        let look = OutputLook(padding: .init(all: 10), ratio: ratio)
        #expect(look.padding(around: CGSize(width: 100, height: 100), scale: 1) == look.padding)
    }

    /// The numbers in spec/UI.md 3.
    @Test func atFirstTheShadowHasHalfTheRoomOfASystemWindow() {
        let look = OutputLook(preferences: preferences, style: .transparent), padding = look.padding
        #expect(look.shadow == OutputLook.Shadow(sigma: 10, offsetY: 9, opacity: 0.715 * 0.75))
        #expect((padding.top, padding.left, padding.bottom, padding.right) == (19, 28, 37, 28))
        preferences[Key.shadowRoom] = OutputLook.shadowRoom.upperBound
        let system = OutputLook(preferences: preferences, style: .transparent), most = system.padding
        #expect(OutputLook.shadowRoom == 0...56 && system.shadow == .system)
        #expect((most.top, most.left, most.bottom, most.right) == (38, 56, 74, 56))
    }

    @Test(arguments: [ShadowChoice.system, .soft], [1.0, 13, 28, 56]) func theShadowFillsItsRoom(shadow: ShadowChoice, room: Double) throws {
        preferences[Key.shadow] = shadow
        preferences[Key.shadowRoom] = room
        let look = OutputLook(preferences: preferences, style: .transparent), cast = try #require(look.shadow), own = try #require(OutputLook.Shadow(shadow))
        #expect(abs(cast.reach - room) < 1e-9 && look.padding.left == look.padding.right && abs(look.padding.left - room) < 1e-9)
        #expect(abs(cast.offsetY / cast.sigma - own.offsetY / own.sigma) < 1e-9, "it keeps its shape")
        #expect(cast.reach < own.reach - 1e-9 ? cast.opacity < own.opacity && cast.opacity > own.opacity / 2 : cast.opacity == own.opacity)
        #expect(abs(look.padding.bottom - look.padding.top - 2 * cast.offsetY) < 1e-9 && look.padding.top > 0)
    }

    @Test func withoutRoomThereIsNoShadowAndWithoutAShadowNoRoom() {
        preferences[Key.shadowRoom] = 0
        let tight = OutputLook(preferences: preferences, style: .transparent)
        #expect(tight == OutputLook(cornerRadius: OutputLook.systemCornerRadius))
        preferences[Key.shadowRoom] = 56
        preferences[Key.shadow] = ShadowChoice.none
        #expect(OutputLook(preferences: preferences, style: .transparent) == tight)
    }

    @Test(arguments: [(-5.0, 0.0), (900, 56)]) func thereIsALimitToTheRoom(stored: Double, room: Double) {
        preferences[Key.shadowRoom] = stored
        #expect(OutputLook(preferences: preferences, style: .transparent).padding.left == room)
    }

    @Test func theRoomBelongsToTransparentImages() {
        let before = OutputLook(preferences: preferences, style: .backdrop)
        preferences[Key.shadowRoom] = 5
        #expect(OutputLook(preferences: preferences, style: .backdrop) == before && before.shadow == .system)
        #expect(OutputLook(preferences: preferences, style: .plain) == OutputLook())
    }

    @Test func ratioAndWatermarkBelongToTheBackdrop() {
        preferences[Key.outputRatio] = .square
        preferences[Key.watermark] = "  Aurora \n"
        for style in [OutputStyle.transparent, .plain] {
            let look = OutputLook(preferences: preferences, style: style)
            #expect(look.ratio == nil && look.watermark == nil && look.backdrop == nil)
        }
        let look = OutputLook(preferences: preferences, style: .backdrop)
        #expect(look.ratio == 1 && look.watermark == "Aurora")
    }

    @Test func aPictureOfTheUserIsABackdrop() {
        let id = UUID().uuidString
        preferences[Key.backdrop] = .picture
        preferences[Key.backdropPicture] = id
        #expect(OutputLook(preferences: preferences, style: .backdrop).backdrop == .picture(id))
        // Until somebody has loaded it, and for good when that is not possible.
        let look = Look(OutputLook(preferences: preferences, style: .backdrop), around: (100, 100), scale: 1)
        #expect(look.stops == [ColorStop(position: 0, red: 0x3A, green: 0x3D, blue: 0x46)] && look.backdrop == nil)
    }

    @Test func aWindowKeepsItsOwnCorners() {
        let look = OutputLook(cornerRadius: 30, padding: .init(all: 10))
        #expect(Look(look, around: (900, 900), scale: 2).cornerRadius == 30)
        let shaped = Look(look, around: (900, 900), scale: 2, isShaped: true)
        #expect(shaped.cornerRadius == OutputLook.systemCornerRadius && shaped.contentIsShaped)
    }
}
