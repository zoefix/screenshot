import Foundation
import ScreenshotCore
import ScreenshotKit

/// Talks to the service of a model. Nothing of it is kept: no cookies, no cache, no passwords. The key goes to the address
/// that it was given for, and to nobody else.
struct ModelConnection: Sendable {
    /// Why there is no answer that could be read.
    struct Refusal: Error {
        /// Of HTTP. 0 when there was no answer at all.
        var status = 0
        var problem: ModelProblem
        /// Somebody was there, but the connection broke. That happens when one was kept open for too long, and hardly ever twice.
        var isBroken = false
    }

    private static let longestAnswer = 4 << 20, longestRefusal = 1 << 16

    let access: ModelAccess
    private let session: URLSession

    init(_ access: ModelAccess, configuration: URLSessionConfiguration = .ephemeral) {
        self.access = access
        configuration.httpShouldSetCookies = false
        configuration.httpCookieStorage = nil
        configuration.urlCredentialStorage = nil
        configuration.urlCache = nil
        configuration.requestCachePolicy = .reloadIgnoringLocalCacheData
        configuration.tlsMinimumSupportedProtocolVersion = .TLSv12
        // A model on this Mac may have to be loaded first, and some think for a while before they say anything.
        configuration.timeoutIntervalForRequest = 90
        configuration.timeoutIntervalForResource = 300
        // The system would tell the versions of the app and of macOS.
        configuration.httpAdditionalHeaders = ["User-Agent": AppIdentity.name]
        session = URLSession(configuration: configuration)
    }

    func close() { session.invalidateAndCancel() }

    /// Hands on the answer in pieces as they arrive, for as long as `take` wants more of them.
    func send(_ request: TranslationRequest, take: (Data) async -> Bool) async throws(Refusal) {
        let prepared = try prepare(request)
        do {
            let (bytes, response) = try await session.bytes(for: prepared, delegate: Straight())
            defer { bytes.task.cancel() }
            guard let response = response as? HTTPURLResponse else { throw Refusal(problem: .noAnswer) }
            guard (200..<300).contains(response.statusCode) else {
                throw await refusal(response, body: try Self.start(of: bytes))
            }
            var piece = Data(), length = 0
            for try await byte in bytes {
                piece.append(byte)
                // An event of a stream ends with a line.
                guard byte == UInt8(ascii: "\n") || piece.count >= 8192 else { continue }
                length += piece.count
                guard length <= Self.longestAnswer, await take(piece) else { return }
                piece.removeAll(keepingCapacity: true)
            }
            if !piece.isEmpty { _ = await take(piece) }
        } catch let refusal as Refusal {
            throw refusal
        } catch {
            throw Refusal(problem: .unreachable, isBroken: (error as? URLError)?.code == .networkConnectionLost)
        }
    }

    private func prepare(_ request: TranslationRequest) throws(Refusal) -> URLRequest {
        guard let url = URL(string: request.url), ModelAccess.host(of: request.url) == access.host else {
            throw Refusal(problem: .badAddress)
        }
        // Anything else could end the header and begin another one.
        guard access.key.utf8.allSatisfy({ (0x21...0x7E).contains($0) }) else { throw Refusal(problem: .badKey) }
        var result = URLRequest(url: url)
        if !request.body.isEmpty {
            result.httpMethod = "POST"
            result.httpBody = request.body
        }
        for (name, value) in request.headers { result.setValue(value, forHTTPHeaderField: name) }
        if !access.key.isEmpty { result.setValue(request.keyPrefix + access.key, forHTTPHeaderField: request.keyHeader) }
        return result
    }

    private static func start(of bytes: URLSession.AsyncBytes) async throws -> Data {
        var body = Data()
        for try await byte in bytes {
            body.append(byte)
            if body.count >= longestRefusal { break }
        }
        return body
    }

    private func refusal(_ response: HTTPURLResponse, body: Data) -> Refusal {
        let status = UInt16(clamping: response.statusCode)
        let failure = translationFailure(status: status, body: body, retryAfter: response.value(forHTTPHeaderField: "Retry-After"))
        return Refusal(status: response.statusCode, problem: ModelProblem(failure))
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
