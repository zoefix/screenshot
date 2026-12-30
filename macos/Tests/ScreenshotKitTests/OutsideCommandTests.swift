import Foundation
import Testing
@testable import ScreenshotKit

/// Any web page can open an address, so nothing but the few that there are may get through.
@Suite struct OutsideCommandTests {
    private static let addresses: [(String, OutsideCommand)] = [
        ("screenshot://capture/area", .capture(.area, delay: 0)), ("screenshot://capture/window", .capture(.window, delay: 0)),
        ("screenshot://capture/screen", .capture(.screen, delay: 0)), ("screenshot://capture/last", .capture(.last, delay: 0)),
        ("screenshot://capture/text", .capture(.text, delay: 0)), ("screenshot://capture/translation", .capture(.translation, delay: 0)),
        ("screenshot://capture/recording", .selectRecording), ("screenshot://recording/stop", .stopRecording),
        ("screenshot://replay/save", .saveReplay), ("screenshot://clipboard/edit", .clipboard(.edit)),
        ("screenshot://clipboard/pin", .clipboard(.pin)), ("screenshot://clipboard/text", .clipboard(.text)),
        ("screenshot://clipboard/translation", .clipboard(.translation)), ("screenshot://history", .history),
        ("screenshot://settings", .settings),
    ]

    private func command(_ address: String) -> OutsideCommand? { URL(string: address).flatMap { OutsideCommand($0) } }

    @Test func everyAddressIsUnderstoodAndWrittenTheSameWay() {
        for (address, wanted) in Self.addresses {
            #expect(command(address) == wanted, "\(address)")
            #expect(wanted.url.absoluteString == address)
        }
    }

    @Test func capturesCanWait() {
        for capture in OutsideCommand.Capture.allCases {
            for seconds in [1, 3, 10, 60] {
                let address = "screenshot://capture/\(capture.rawValue)?delay=\(seconds)", wanted = OutsideCommand.capture(capture, delay: seconds)
                #expect(command(address) == wanted && wanted.url.absoluteString == address)
            }
        }
        // Whoever writes one cannot write what nobody would understand.
        #expect(OutsideCommand.capture(.area, delay: 90).url.absoluteString == "screenshot://capture/area?delay=60")
    }

    @Test(arguments: [
        // Nothing of the kind.
        "screenshot://", "screenshot:capture/area", "screenshot:///capture/area", "https://capture/area", "file:///capture/area",
        "screenshot://capture", "screenshot://capture/", "screenshot://capture/everything", "screenshot://recording/start",
        "screenshot://open?file=/etc/passwd", "screenshot://settings/translation",
        // Something around it.
        "screenshot://user@capture/area", "screenshot://user:password@capture/area", "screenshot://capture:80/area",
        "screenshot://capture/area#top", "screenshot://capture/area/", "screenshot://capture//area", "screenshot://capture/./area",
        "screenshot://capture/window/../area", "screenshot://history/", "screenshot://history?",
        // Written in another way.
        "screenshot://capture/%61rea", "screenshot://capture%2Farea", "screenshot://capture/Area", "screenshot://CAPTURE/area",
        "SCREENSHOT://capture/area", "screenshot://capture/area%00", "screenshot://capture/%E5%8D%80",
        // Parameters that are wrong, unknown or too many.
        "screenshot://capture/area?", "screenshot://capture/area?delay", "screenshot://capture/area?delay=", "screenshot://capture/area?delay=0",
        "screenshot://capture/area?delay=61", "screenshot://capture/area?delay=-3", "screenshot://capture/area?delay=+3",
        "screenshot://capture/area?delay=03", "screenshot://capture/area?delay=3.5", "screenshot://capture/area?delay=3s",
        "screenshot://capture/area?delay=99999999999999999999", "screenshot://capture/area?Delay=3", "screenshot://capture/area?delay=%33",
        "screenshot://capture/area?delay=3&", "screenshot://capture/area?delay=3&delay=3", "screenshot://capture/area?delay=5&delay=3",
        "screenshot://capture/area?save=/tmp/x.png", "screenshot://capture/area?delay=3&save=/tmp/x.png",
        // Those that cannot wait.
        "screenshot://capture/recording?delay=3", "screenshot://recording/stop?delay=3", "screenshot://replay/save?delay=3",
        "screenshot://clipboard/edit?delay=3", "screenshot://history?delay=3",
    ])
    func everythingElseIsRefused(address: String) {
        #expect(command(address) == nil)
    }

    @Test func longAddressesAreNotEvenLookedAt() {
        let zeros = String(repeating: "0", count: 5000), more = String(repeating: "&delay=3", count: 500)
        #expect(command("screenshot://capture/area?delay=\(zeros)3") == nil)
        #expect(command("screenshot://capture/area?delay=3" + more) == nil)
        // The longest one that there is has a lot of room left.
        #expect(OutsideCommand.capture(.translation, delay: 60).url.absoluteString.utf8.count < 60)
    }
}
