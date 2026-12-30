import Testing
@testable import ScreenshotKit

struct LocalizationTests {
    @Test(arguments: [
        ("文字會送到 %@，費用由你支付", "api.example.com", "文字會送到 api.example.com，費用由你支付"),
        ("文字會送到 %@，費用由你支付", "上面的網址", "文字會送到上面的網址，費用由你支付"),
        ("%@ 不接受這把金鑰", "其他相容服務", "其他相容服務不接受這把金鑰"),
        ("還沒有 %@ 的金鑰", "Kimi", "還沒有 Kimi 的金鑰"),
        ("還沒有 %@ 的金鑰", "其他 服務", "還沒有其他 服務的金鑰"),
        ("Text goes to %@ now", "上面的網址", "Text goes to 上面的網址 now"),
        ("%@に送信", "上記のアドレス", "上記のアドレスに送信"),
        ("在 %@ 中", "", "在  中"),
    ])
    func aChineseWordNeedsNoSpaceBesideIt(text: String, word: String, result: String) {
        #expect(Localization.filled(text, [word]) == result)
    }

    @Test func numbersKeepTheirs() {
        #expect(Localization.filled("%@ 再 %d 秒後繼續", ["其他相容服務", 5]) == "其他相容服務再 5 秒後繼續")
    }
}
