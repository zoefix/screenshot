import Foundation
import Synchronization
@testable import UpdaterKit

/// Answers requests from memory, so that no test needs a network.
final class StubProtocol: URLProtocol {
    struct Answer: Sendable {
        var status = 200
        var headers: [String: String] = [:]
        var body = Data()
        var redirect: String?
        /// How the connection breaks after the body.
        var error: URLError.Code?
        var neverEnds = false
    }

    private static let answers = Mutex<[String: Answer]>([:])
    private static let requests = Mutex<[String: URLRequest]>([:])

    /// Tests run side by side, so each of them has to use addresses of its own.
    static func makeClient(_ source: UpdateSource, _ answers: [String: Answer]) -> HTTPClient {
        Self.answers.withLock { $0.merge(answers) { _, new in new } }
        let configuration = HTTPClient.isolated()
        configuration.protocolClasses = [StubProtocol.self]
        return HTTPClient(source: source, version: "1.0.0", configuration: configuration)
    }

    static func request(to address: String) -> URLRequest? {
        requests.withLock { $0[address] }
    }

    override class func canInit(with request: URLRequest) -> Bool { true }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }

    override func startLoading() {
        let request = self.request, address = request.url?.absoluteString ?? ""
        Self.requests.withLock { $0[address] = request }
        guard let url = request.url, let answer = Self.answers.withLock({ $0[address] }) else {
            client?.urlProtocol(self, didFailWithError: URLError(.unsupportedURL))
            return
        }
        if let redirect = answer.redirect.flatMap(URL.init(string:)) {
            let response = HTTPURLResponse(url: url, statusCode: 302, httpVersion: "HTTP/1.1", headerFields: nil)!
            client?.urlProtocol(self, wasRedirectedTo: URLRequest(url: redirect), redirectResponse: response)
            return
        }
        let response = HTTPURLResponse(
            url: url, statusCode: answer.status, httpVersion: "HTTP/1.1", headerFields: answer.headers)!
        client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
        if !answer.body.isEmpty { client?.urlProtocol(self, didLoad: answer.body) }
        if let error = answer.error {
            client?.urlProtocol(self, didFailWithError: URLError(error))
        } else if !answer.neverEnds {
            client?.urlProtocolDidFinishLoading(self)
        }
    }

    override func stopLoading() {}
}
