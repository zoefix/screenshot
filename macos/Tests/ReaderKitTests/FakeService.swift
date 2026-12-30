import Foundation
import ScreenshotKit
import Synchronization
@testable import ReaderKit

/// The service of a model that answers from memory, so that no test needs a network. Every test has one of its own.
final class FakeService: Sendable {
    struct Answer: Sendable {
        var status = 200
        var headers: [String: String] = [:]
        var body = ""
        var redirect: String?
        /// How the connection breaks after the body.
        var error: URLError.Code?
        var neverEnds = false
    }

    struct Question: Sendable {
        let path: String
        let headers: [String: String]
        let body: String

        /// The identifiers of the texts that somebody wants to have translated. The instructions have an example with one, too.
        var ids: [Int] { body.matches(of: /\\"id\\":(\d+),\\"role\\"/).compactMap { Int($0.1) } }
    }

    let host = "\(UUID().uuidString.lowercased()).example"
    private let answer: @Sendable (Question, Int) -> Answer
    private let asked = Mutex<[Question]>([])

    /// `answer` gets every question together with its number, which begins at 0.
    init(_ answer: @escaping @Sendable (Question, Int) -> Answer) {
        self.answer = answer
        Line.services.withLock { $0[host] = self }
    }

    var questions: [Question] { asked.withLock { $0 } }

    func access(
        _ service: ModelService = .custom, _ protocol: ModelProtocol = .chat, model: String = "m", options: ModelOptions = ModelOptions(),
        key: String = "sk-1"
    ) -> ModelAccess {
        ModelAccess(service, `protocol`, endpoint: "https://\(host)/v1", model: ModelChoice(id: model), options: options, key: key)
    }

    func connect(_ access: ModelAccess) -> ModelConnection {
        let configuration = URLSessionConfiguration.ephemeral
        configuration.protocolClasses = [Line.self]
        return ModelConnection(access, configuration: configuration)
    }

    func translator(_ access: ModelAccess? = nil, target: String = "zh-Hant", glossary: Glossary = Glossary()) -> ModelTranslator {
        let access = access ?? self.access()
        return ModelTranslator(access: access, target: target, glossary: glossary) { self.connect(access) }
    }

    /// What services send while a model writes these translations.
    static func stream(_ texts: [Int: String], _ protocol: ModelProtocol = .chat, isComplete: Bool = true) -> String {
        var events: [String] = [], rest = Substring(written(texts))
        while !rest.isEmpty {
            let part = String(rest.prefix(7))
            let content: [String: Any] = switch `protocol` {
            case .chat: ["choices": [["index": 0, "delta": ["content": part]] as [String: Any]]]
            case .responses: ["type": "response.output_text.delta", "delta": part]
            case .messages: ["type": "content_block_delta", "delta": ["type": "text_delta", "text": part]]
            case .interactions: ["event_type": "step.delta", "delta": ["type": "text", "text": part]]
            }
            events.append(event(content))
            rest = rest.dropFirst(7)
        }
        guard isComplete else { return events.joined() }
        let end: [String: Any] = switch `protocol` {
        case .chat: ["choices": [["index": 0, "delta": [:], "finish_reason": "stop"] as [String: Any]]]
        case .responses: ["type": "response.completed", "response": ["status": "completed"]]
        case .messages: ["type": "message_stop"]
        case .interactions: ["event_type": "interaction.completed", "interaction": ["status": "completed"]]
        }
        return (events + [event(end)]).joined()
    }

    /// The same all at once, from a service that does not stream.
    static func whole(_ texts: [Int: String]) -> String {
        json(["choices": [["index": 0, "message": ["role": "assistant", "content": written(texts)], "finish_reason": "stop"] as [String: Any]]])
    }

    private static func written(_ texts: [Int: String]) -> String {
        json(["items": texts.sorted { $0.key < $1.key }.map { ["id": $0.key, "text": $0.value] as [String: Any] }])
    }

    private static func event(_ content: [String: Any]) -> String { "data: " + json(content) + "\n\n" }

    private static func json(_ content: [String: Any]) -> String {
        String(decoding: try! JSONSerialization.data(withJSONObject: content), as: UTF8.self)
    }

    private func reply(to question: Question) -> Answer {
        let number = asked.withLock { asked in
            asked.append(question)
            return asked.count - 1
        }
        return answer(question, number)
    }

    private final class Line: URLProtocol {
        static let services = Mutex<[String: FakeService]>([:])

        override class func canInit(with request: URLRequest) -> Bool { true }
        override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }

        override func startLoading() {
            guard let url = request.url, let service = Self.services.withLock({ $0[url.host() ?? ""] }) else {
                client?.urlProtocol(self, didFailWithError: URLError(.cannotFindHost))
                return
            }
            let question = Question(path: url.path(), headers: request.allHTTPHeaderFields ?? [:], body: Self.body(of: request))
            let answer = service.reply(to: question)
            if let redirect = answer.redirect.flatMap(URL.init(string:)) {
                let response = HTTPURLResponse(url: url, statusCode: 307, httpVersion: "HTTP/1.1", headerFields: ["Location": redirect.absoluteString])!
                client?.urlProtocol(self, wasRedirectedTo: URLRequest(url: redirect), redirectResponse: response)
                // For those who do not follow.
                client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
                client?.urlProtocolDidFinishLoading(self)
                return
            }
            // Without a type the system holds back the beginning, to find out what it is.
            let headers = answer.headers.merging(["Content-Type": "text/event-stream"]) { own, _ in own }
            let response = HTTPURLResponse(url: url, statusCode: answer.status, httpVersion: "HTTP/1.1", headerFields: headers)!
            client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
            if !answer.body.isEmpty { client?.urlProtocol(self, didLoad: Data(answer.body.utf8)) }
            if let error = answer.error {
                // As in a real network, what came before has arrived by then.
                if !answer.body.isEmpty { Thread.sleep(forTimeInterval: 0.05) }
                client?.urlProtocol(self, didFailWithError: URLError(error))
            } else if !answer.neverEnds {
                client?.urlProtocolDidFinishLoading(self)
            }
        }

        override func stopLoading() {}

        /// The body arrives here as a stream, whatever it was before.
        private static func body(of request: URLRequest) -> String {
            guard let stream = request.httpBodyStream else { return String(decoding: request.httpBody ?? Data(), as: UTF8.self) }
            stream.open()
            defer { stream.close() }
            var data = Data(), buffer = [UInt8](repeating: 0, count: 65_536)
            while true {
                let count = stream.read(&buffer, maxLength: buffer.count)
                guard count > 0 else { return String(decoding: data, as: UTF8.self) }
                data.append(contentsOf: buffer[..<count])
            }
        }
    }
}
