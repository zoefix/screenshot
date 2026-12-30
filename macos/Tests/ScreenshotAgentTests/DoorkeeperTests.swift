import ScreenshotKit
import Testing
@testable import ScreenshotAgent

@Suite struct DoorkeeperTests {
    /// A door with a clock that somebody has to move, and whoever has come in.
    private final class House {
        var time = ContinuousClock.now
        var isBusy = false
        private(set) var guests: [OutsideCommand] = []
        private(set) lazy var door = Doorkeeper(now: { [unowned self] in time })

        init(isOpen: Bool = true) {
            door.isBusy = { [unowned self] in isBusy }
            door.onCommand = { [unowned self] in guests.append($0) }
            if isOpen { door.open() }
        }
    }

    @Test func oneAtATime() {
        let house = House()
        for _ in 0..<5 { house.door.receive(.history) }
        house.time += .milliseconds(499)
        house.door.receive(.settings)
        #expect(house.guests == [.history])
        house.time += .milliseconds(1)
        house.door.receive(.settings)
        #expect(house.guests == [.history, .settings])
    }

    /// Whoever comes at the wrong moment is not kept for later, when nobody expects it any more.
    @Test func nobodyInterrupts() {
        let house = House()
        house.isBusy = true
        house.door.receive(.capture(.area, delay: 0))
        house.isBusy = false
        #expect(house.guests.isEmpty)
        // This one has not used up the time of the next.
        house.door.receive(.history)
        #expect(house.guests == [.history])
    }

    /// The app may have been started by the address.
    @Test func theFirstOneWaitsUntilTheAppIsReady() {
        let house = House(isOpen: false)
        house.door.receive(.capture(.screen, delay: 0))
        house.door.receive(.settings)
        #expect(house.guests.isEmpty)
        house.door.open()
        #expect(house.guests == [.capture(.screen, delay: 0)])
        // It has come in once and for all.
        house.time += .seconds(1)
        house.door.open()
        #expect(house.guests.count == 1)
    }

    @Test func whoeverWaitsMayBeTurnedAway() {
        let house = House(isOpen: false)
        house.door.receive(.capture(.screen, delay: 0))
        house.door.open(turningAway: true)
        #expect(house.guests.isEmpty)
        house.door.receive(.history)
        #expect(house.guests == [.history])
    }
}
