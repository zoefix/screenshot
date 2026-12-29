import Foundation
import Synchronization

enum TransferError: Error, Equatable {
    case status(Int)
    /// An address outside the allowed ones, whether asked for or redirected to.
    case forbidden
    case tooLarge
    case incomplete
}

/// One request and its answer, kept in memory or written to a file. Stops at the first forbidden address and at the
/// first byte beyond the limit.
final class Transfer: NSObject, URLSessionDataDelegate, Sendable {
    private typealias Answer = Result<Data, any Error>
    private typealias Waiting = CheckedContinuation<Data, any Error>

    private struct State {
        var received = 0
        var body = Data()
        var lastReport: ContinuousClock.Instant?
        var failure: (any Error)?
        var answer: Answer?
        var waiting: Waiting?
    }

    private let source: UpdateSource
    private let limit: Int
    private let file: FileHandle?
    private let onProgress: (@Sendable (Double) -> Void)?
    private let state = Mutex(State())

    /// `onProgress` gets the share of `limit` that has arrived, at most ten times a second and once at the end.
    init(source: UpdateSource, limit: Int, file: FileHandle? = nil, onProgress: (@Sendable (Double) -> Void)? = nil) {
        self.source = source
        self.limit = limit
        self.file = file
        self.onProgress = onProgress
        super.init()
    }

    func run(_ request: URLRequest, in session: URLSession) async throws -> Data {
        defer { session.finishTasksAndInvalidate() }
        guard source.permits(request.url) else { throw TransferError.forbidden }
        let task = session.dataTask(with: request)
        return try await withTaskCancellationHandler {
            try await withCheckedThrowingContinuation { (waiting: Waiting) in
                // A cancellation may have ended the task already.
                let answer = state.withLock { state -> Answer? in
                    if state.answer == nil { state.waiting = waiting }
                    return state.answer
                }
                if let answer { waiting.resume(with: answer) } else { task.resume() }
            }
        } onCancel: {
            task.cancel()
        }
    }

    private func stop(_ task: URLSessionTask, because failure: any Error) {
        state.withLock { state in
            if state.failure == nil { state.failure = failure }
        }
        task.cancel()
    }

    // MARK: URLSessionDataDelegate

    func urlSession(
        _ session: URLSession, task: URLSessionTask, willPerformHTTPRedirection response: HTTPURLResponse,
        newRequest request: URLRequest, completionHandler: @escaping @Sendable (URLRequest?) -> Void
    ) {
        guard source.permits(request.url) else {
            stop(task, because: TransferError.forbidden)
            completionHandler(nil)
            return
        }
        completionHandler(request)
    }

    /// Nobody gets to ask for a password: the system checks the server, everything else is refused.
    func urlSession(
        _ session: URLSession, task: URLSessionTask, didReceive challenge: URLAuthenticationChallenge,
        completionHandler: @escaping @Sendable (URLSession.AuthChallengeDisposition, URLCredential?) -> Void
    ) {
        let isServerCheck = challenge.protectionSpace.authenticationMethod == NSURLAuthenticationMethodServerTrust
        completionHandler(isServerCheck ? .performDefaultHandling : .cancelAuthenticationChallenge, nil)
    }

    func urlSession(
        _ session: URLSession, dataTask: URLSessionDataTask, didReceive response: URLResponse,
        completionHandler: @escaping @Sendable (URLSession.ResponseDisposition) -> Void
    ) {
        guard let reason = reasonToRefuse(response) else {
            completionHandler(.allow)
            return
        }
        stop(dataTask, because: reason)
        completionHandler(.cancel)
    }

    private func reasonToRefuse(_ response: URLResponse) -> TransferError? {
        guard let http = response as? HTTPURLResponse, source.permits(http.url) else { return .forbidden }
        if http.statusCode != 200 { return .status(http.statusCode) }
        return http.expectedContentLength > Int64(limit) ? .tooLarge : nil
    }

    func urlSession(_ session: URLSession, dataTask: URLSessionDataTask, didReceive data: Data) {
        let isWanted = state.withLock { state -> Bool in
            guard state.failure == nil else { return false }
            state.received += data.count
            if file == nil, state.received <= limit { state.body.append(data) }
            return true
        }
        guard isWanted else { return }
        guard received <= limit else {
            stop(dataTask, because: TransferError.tooLarge)
            return
        }
        do {
            try file?.write(contentsOf: data)
            reportProgress()
        } catch {
            stop(dataTask, because: UpdateError(.unknown, "Writing the download", error))
        }
    }

    func urlSession(_ session: URLSession, task: URLSessionTask, didCompleteWithError error: (any Error)?) {
        let (waiting, answer) = state.withLock { state -> (Waiting?, Answer) in
            let failure = state.failure ?? error
            let answer = failure.map { Answer.failure($0) } ?? Answer.success(state.body)
            let waiting = state.waiting
            state.answer = answer
            state.waiting = nil
            return (waiting, answer)
        }
        waiting?.resume(with: answer)
    }

    // MARK: Progress

    var received: Int { state.withLock { $0.received } }

    private func reportProgress() {
        guard let onProgress else { return }
        let share = state.withLock { state -> Double? in
            let now = ContinuousClock.now
            let isDue = state.lastReport.map { now - $0 >= .milliseconds(100) } ?? true
            guard isDue || state.received == limit else { return nil }
            state.lastReport = now
            return Double(state.received) / Double(limit)
        }
        if let share { onProgress(share) }
    }
}
