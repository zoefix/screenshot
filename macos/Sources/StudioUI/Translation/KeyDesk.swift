import Foundation
import ScreenshotKit

/// Looks after the keys of models. Studio itself gets neither to the keychain nor to the network.
nonisolated protocol KeyDesk: Sendable {
    func ask(_ order: KeyOrder) async throws -> KeyAnswer
}

/// Has the main program do it, in a process that ends with the answer.
nonisolated struct KeyProcess: KeyDesk {
    var program = AppPaths.agent

    @concurrent
    func ask(_ order: KeyOrder) async throws -> KeyAnswer {
        let pipe = Pipe()
        // Small enough for the pipe to keep until somebody reads it. A key never becomes an argument, which everybody could see.
        try pipe.fileHandleForWriting.write(contentsOf: JSONEncoder().encode(order))
        try pipe.fileHandleForWriting.close()
        let run = Run(program, [KeyOrder.argument], input: pipe.fileHandleForReading)
        let data = try await withTaskCancellationHandler { try await run.output() } onCancel: { run.stop() }
        return try JSONDecoder().decode(KeyAnswer.self, from: data)
    }
}
