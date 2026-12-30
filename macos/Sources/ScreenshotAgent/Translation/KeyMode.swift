import Darwin
import Foundation
import ScreenshotKit

/// What this executable does when Studio has started it to look after a key: Studio itself gets neither to the keychain nor to
/// the network.
enum KeyMode {
    private static let longestOrder = 1 << 16

    static func answerIfAsked() {
        guard CommandLine.arguments.count == 2, CommandLine.arguments[1] == KeyOrder.argument else { return }
        guard PeerRequirement.isMet(by: getppid(), for: AppIdentity.studioBundleID),
              let data = try? FileHandle.standardInput.read(upToCount: longestOrder),
              let order = try? JSONDecoder().decode(KeyOrder.self, from: data)
        else { exit(EXIT_FAILURE) }
        // Nobody is left to get the answer when Studio has quit.
        let parent = DispatchSource.makeProcessSource(identifier: getppid(), eventMask: .exit, queue: .main)
        parent.setEventHandler { exit(EXIT_FAILURE) }
        parent.activate()
        Task {
            let answer = await answer(order, keys: ModelKeys()) { await ask($0) }
            guard let data = try? JSONEncoder().encode(answer), (try? FileHandle.standardOutput.write(contentsOf: data)) != nil else { exit(EXIT_FAILURE) }
            exit(EXIT_SUCCESS)
        }
        dispatchMain()
    }

    static func answer(_ order: KeyOrder, keys: any KeyKeeping, check: (ModelAccess) async -> ModelCheck) async -> KeyAnswer {
        var access = order.access
        switch order.action {
        case .look:
            return KeyAnswer(isKept: keys.hasKey(for: access))
        case .keep:
            let isKept = keys.keep(access.key, for: access)
            return KeyAnswer(isKept: isKept || keys.hasKey(for: access))
        case .forget:
            return KeyAnswer(isKept: !keys.forget(access))
        case .check:
            let isKept = keys.hasKey(for: access)
            if access.key.isEmpty, isKept { access.key = keys.key(for: access) ?? "" }
            guard !access.key.isEmpty || !access.service.needsKey else { return KeyAnswer(isKept: isKept, check: ModelCheck(problem: .noKey)) }
            return KeyAnswer(isKept: isKept, check: await check(access))
        }
    }

    /// Only the reader gets to the network.
    private static func ask(_ access: ModelAccess) async -> ModelCheck {
        guard let data = try? JSONEncoder().encode(access) else { return ModelCheck(problem: .badAddress) }
        let connection = ServiceConnection<any ReaderProtocol>(AppIdentity.readerBundleID, (any ReaderProtocol).self)
        defer { connection.close() }
        let answer = try? await connection.call { (reader: any ReaderProtocol, answer: SingleAnswer<Data?>) in
            reader.check(data) { answer.succeed($0) }
        }
        return (answer ?? nil).flatMap { try? JSONDecoder().decode(ModelCheck.self, from: $0) } ?? ModelCheck(problem: .noAnswer)
    }
}
