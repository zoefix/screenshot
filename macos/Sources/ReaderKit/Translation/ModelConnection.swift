import Foundation
import ScreenshotCore
import ScreenshotKit

/// Talks to the service of a model. Nothing of it is kept: no cookies, no cache, no passwords. The key goes to the address
/// that it was given for, and to nobody else.
struct ModelConnection: Sendable {
    /// In bytes. Most of a stream is what is around every single word that a model thinks.
    private static let longestStream = 64 << 20, longestAnswer = 4 << 20, longestRefusal = 1 << 16
    /// In seconds, for everything that belongs to one request.
    private static let longest = 1_800.0

    let access: ModelAccess
    private let session: URLSession
    private let onWait: @Sendable (Double) -> Void

    /// `onWait` gets to know that there may be nothing for so many seconds, before every request and with everything that comes.
    init(_ access: ModelAccess, configuration: URLSessionConfiguration = .ephemeral, onWait: @escaping @Sendable (Double) -> Void = { _ in }) {
        self.access = access
        self.onWait = onWait
        configuration.httpShouldSetCookies = false
        configuration.httpCookieStorage = nil
        configuration.urlCredentialStorage = nil
        configuration.urlCache = nil
        configuration.requestCachePolicy = .reloadIgnoringLocalCacheData
        configuration.tlsMinimumSupportedProtocolVersion = .TLSv12
        configuration.timeoutIntervalForResource = Self.longest
        // The system would tell the versions of the app and of macOS.
        configuration.httpAdditionalHeaders = ["User-Agent": AppIdentity.name]
        session = URLSession(configuration: configuration)
    }

    func close() { session.invalidateAndCancel() }

    /// In seconds: how long a service may be silent. Some say nothing at all while they think, others until everything is written,
    /// and a model on this Mac may have to be loaded first.
    static func patience(with request: TranslationRequest, isOnThisMac: Bool) -> Double {
        guard !request.body.isEmpty else { return 30 }
        let thought: Double = switch request.effort {
        case .off, .minimal, .low: 90
        // Nobody knows how long a model thinks that nobody knows.
        case nil, .on, .medium, .high: 240
        case .xhigh, .max: 540
        }
        return max(thought, isOnThisMac ? 240 : 0) + (request.wishes.contains(.stream) ? 0 : 240)
    }

    /// Hands on the answer in pieces as they arrive, for as long as `take` wants more of them.
    func send(_ request: TranslationRequest, take: (Data) async -> Bool) async throws(ModelRefusal) {
        try await send(request, atMost: Self.longestStream, take: take)
    }

    private func send(_ request: TranslationRequest, atMost longest: Int, take: (Data) async -> Bool) async throws(ModelRefusal) {
        var prepared = try prepare(request)
        let patience = Self.patience(with: request, isOnThisMac: access.isOnThisMac)
        prepared.timeoutInterval = patience
        do {
            onWait(patience)
            let (bytes, response) = try await session.bytes(for: prepared, delegate: Straight())
            defer { bytes.task.cancel() }
            guard let response = response as? HTTPURLResponse else { throw ModelRefusal(problem: .noAnswer) }
            guard (200..<300).contains(response.statusCode) else {
                throw refusal(response, body: try await Self.start(of: bytes), to: request)
            }
            var piece = Data(), length = 0, last = ContinuousClock.now
            for try await byte in bytes {
                piece.append(byte)
                // An event of a stream ends with a line.
                guard byte == UInt8(ascii: "\n") || piece.count >= 8192 else { continue }
                length += piece.count
                if last.duration(to: .now) > .seconds(5) {
                    last = .now
                    onWait(patience)
                }
                guard length <= longest, await take(piece) else { return }
                piece.removeAll(keepingCapacity: true)
            }
            if !piece.isEmpty { _ = await take(piece) }
        } catch let refusal as ModelRefusal {
            throw refusal
        } catch {
            throw ModelRefusal(problem: .unreachable, isBroken: (error as? URLError)?.code == .networkConnectionLost)
        }
    }

    private func prepare(_ request: TranslationRequest) throws(ModelRefusal) -> URLRequest {
        guard let url = URL(string: request.url), ModelAccess.host(of: request.url) == access.host else {
            throw ModelRefusal(problem: .badAddress)
        }
        // Anything else could end the header and begin another one.
        guard access.key.utf8.allSatisfy({ (0x21...0x7E).contains($0) }) else { throw ModelRefusal(problem: .badKey) }
        var result = URLRequest(url: url)
        if !request.body.isEmpty {
            result.httpMethod = "POST"
            result.httpBody = request.body
        }
        for (name, value) in request.headers { result.setValue(value, forHTTPHeaderField: name) }
        if !access.key.isEmpty {
            for place in request.keys { result.setValue(place.prefix + access.key, forHTTPHeaderField: place.header) }
        }
        return result
    }

    /// All of an answer that is no stream.
    func fetch(_ request: TranslationRequest) async throws(ModelRefusal) -> Data {
        let answer = Collected()
        try await send(request, atMost: Self.longestAnswer) { await answer.add($0) }
        return await answer.data
    }

    private actor Collected {
        private(set) var data = Data()

        /// Always wants more.
        func add(_ piece: Data) -> Bool {
            data.append(piece)
            return true
        }
    }

    private static func start(of bytes: URLSession.AsyncBytes) async throws -> Data {
        var body = Data()
        for try await byte in bytes {
            body.append(byte)
            if body.count >= longestRefusal { break }
        }
        return body
    }

    private func refusal(_ response: HTTPURLResponse, body: Data, to request: TranslationRequest) -> ModelRefusal {
        let status = UInt16(clamping: response.statusCode)
        let failure = translationFailure(
            way: access.way, status: status, body: body, retryAfter: response.value(forHTTPHeaderField: "Retry-After"))
        return ModelRefusal(
            status: response.statusCode, problem: ModelProblem(failure), wishes: request.wishes.map(ModelWish.init),
            complaint: translationComplaint(body: body).map(ModelWish.init))
    }

    /// Follows nobody to another place: what is sent is meant for this one.
    private final class Straight: NSObject, URLSessionTaskDelegate {
        func urlSession(
            _ session: URLSession, task: URLSessionTask, willPerformHTTPRedirection response: HTTPURLResponse, newRequest request: URLRequest,
            completionHandler: @escaping (URLRequest?) -> Void
        ) { completionHandler(nil) }
    }
}

extension ModelProblem {
    init(_ failure: TranslationFailure) {
        self = switch failure {
        case .badKey: .badKey
        case .noCredit: .noCredit
        case .tooManyRequests(let seconds): .tooManyRequests(seconds: seconds.map(Int.init))
        case .unknownModel: .unknownModel
        case .overloaded: .overloaded
        case .tooLarge: .tooLarge
        case .refused: .refused
        case .noAnswer: .noAnswer
        case .other(let status): .other(status: Int(status))
        }
    }
}
