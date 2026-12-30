import Foundation
import ScreenshotKit
import Testing

@Suite struct WebLinksTests {
    private func found(_ text: String) -> [String] {
        WebLinks.links(in: text).map { (text as NSString).substring(with: NSRange($0.range)) }
    }

    @Test(arguments: [
        ("See https://example.com/a?b=c. Then", ["https://example.com/a?b=c"]),
        ("請看https://example.com/說明，或是 http://a.example/b", ["https://example.com/", "http://a.example/b"]),
        ("(https://example.com/wiki/Mac_(computer))", ["https://example.com/wiki/Mac_(computer)"]),
        ("WWW.Example.com and www.b.example/x!", ["WWW.Example.com", "www.b.example/x"]),
        ("“https://example.com”\nhttps://b.example", ["https://example.com", "https://b.example"]),
        ("ftp://a.example javascript:alert(1) file:///etc/hosts mail@example.com", []),
        ("https:// www. wwwhat http", []),
        ("", []),
    ])
    func findsPages(text: String, links: [String]) { #expect(found(text) == links) }

    @Test func aShortAddressIsSecure() {
        #expect(WebLinks.links(in: "www.example.com").map(\.url.absoluteString) == ["https://www.example.com"])
    }

    @Test func onlyPagesOpen() {
        #expect(WebLinks.url(of: "https://example.com/a") != nil && WebLinks.url(of: "HTTP://example.com") != nil)
        for text in ["file:///Applications", "x-apple.systempreferences:", "WIFI:S:home;P:secret;;", "example.com", "https:"] {
            #expect(WebLinks.url(of: text) == nil, "\(text)")
        }
    }
}
