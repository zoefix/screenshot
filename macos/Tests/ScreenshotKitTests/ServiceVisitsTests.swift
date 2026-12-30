import Foundation
import Synchronization
import Testing
@testable import ScreenshotKit

struct ServiceVisitsTests {
    private let ends = Ends()

    private final class Ends: Sendable {
        private let count = Mutex(0)
        var number: Int { count.withLock { $0 } }
        func add() { count.withLock { $0 += 1 } }
    }

    @Test func aServiceEndsAfterTheLastVisit() async throws {
        let visits = ServiceVisits(rest: 0.05) { [ends] in ends.add() }
        visits.arrive()
        visits.arrive()
        visits.leave()
        try await Task.sleep(for: .milliseconds(200))
        #expect(ends.number == 0)
        visits.leave()
        for _ in 0..<1_000 where ends.number == 0 { try await Task.sleep(for: .milliseconds(10)) }
        #expect(ends.number == 1)
    }

    /// One job after the other, each with a connection of its own: what the first one has left behind must not end the service
    /// between the others.
    @Test func aNewVisitTakesBackTheEnd() {
        let appointments = Mutex<[@Sendable () -> Void]>([])
        let visits = ServiceVisits(rest: 1, end: { [ends] in ends.add() }, later: { _, end in appointments.withLock { $0.append(end) } })
        for _ in 0..<2 {
            visits.arrive()
            visits.leave()
        }
        let all = appointments.withLock { $0 }
        all[0]()
        #expect(ends.number == 0)
        visits.arrive()
        all[1]()
        #expect(ends.number == 0, "somebody is there")
        visits.leave()
        all[1]()
        #expect(ends.number == 0)
        appointments.withLock { $0[2] }()
        #expect(ends.number == 1)
    }
}
