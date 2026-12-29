import ScreenshotCore
import Testing

@Suite struct ControlTests {
    @Test func writesColorsInEveryNotation() {
        #expect(formatColor(red: 255, green: 0, blue: 0, notation: .hex) == "#FF0000")
        #expect(formatColor(red: 255, green: 0, blue: 0, notation: .rgb) == "rgb(255, 0, 0)")
        #expect(formatColor(red: 255, green: 0, blue: 0, notation: .oklch) == "oklch(62.8% 0.258 29.2)")
    }

    @Test func namesFiles() {
        let context = FileNameContext(
            date: "2026-12-29", time: "14.20.36", app: "A/V 圖片", window: nil, width: 2560, height: 1440, number: 7)
        let name = renderFileName(template: "{app} {window} {date} {time} {width}x{height} {number}", context: context)
        #expect(name == "A-V 圖片 2026-12-29 14.20.36 2560x1440 7")
        #expect(renderFileName(template: "{window}", context: context) == "Screenshot")
    }

    @Test func comparesVersions() {
        #expect(isNewerVersion(candidate: "v1.10.0", current: "1.9.3"))
        #expect(!isNewerVersion(candidate: "1.9.3", current: "1.9.3"))
        #expect(!isNewerVersion(candidate: "latest", current: "1.9.3"))
    }

    @Test func findsAChecksum() {
        let sums = String(repeating: "A1", count: 32) + "  app.zip\n"
        #expect(checksum(sums: sums, fileName: "app.zip") == String(repeating: "a1", count: 32))
        #expect(checksum(sums: sums, fileName: "other.zip") == nil)
    }

    @Test func trustsOnlyGitHub() {
        #expect(isTrustedDownload(url: "https://github.com/zoefix/screenshot/releases"))
        #expect(!isTrustedDownload(url: "https://github.com@example.com/"))
    }
}

@Suite struct ParseReleaseTests {
    /// What GitHub says about a release, cut down to the parts that matter.
    private func answer(draft: Bool = false, size: Int = 24_000_000, host: String = "github.com") -> String {
        """
        {
          "tag_name": "v1.2.0", "name": "Screenshot 1.2", "body": "- 更快",
          "html_url": "https://github.com/zoefix/screenshot/releases/tag/v1.2.0",
          "published_at": "2026-12-29T08:00:00Z", "draft": \(draft), "prerelease": false,
          "assets": [
            { "name": "app.zip", "size": \(size), "browser_download_url": "https://\(host)/app.zip" },
            { "name": "sums.txt", "size": 87, "browser_download_url": "https://github.com/sums.txt" }
          ]
        }
        """
    }

    @Test func readsARelease() throws {
        let release = try parseRelease(json: answer(), archiveName: "app.zip", checksumsName: "sums.txt")
        #expect(release == Release(
            version: "1.2.0", title: "Screenshot 1.2", notes: "- 更快",
            page: "https://github.com/zoefix/screenshot/releases/tag/v1.2.0", publishedAt: "2026-12-29T08:00:00Z",
            archive: "https://github.com/app.zip", archiveSize: 24_000_000, checksums: "https://github.com/sums.txt"))
    }

    @Test func saysWhyThereIsNothingToOffer() {
        func reason(_ json: String, archive: String = "app.zip") -> ReleaseError? {
            #expect(throws: ReleaseError.self) {
                try parseRelease(json: json, archiveName: archive, checksumsName: "sums.txt")
            }
        }
        #expect(reason("{}") == .malformed)
        #expect(reason(answer(draft: true)) == .notPublished)
        #expect(reason(answer(), archive: "other.zip") == .missingAsset)
        #expect(reason(answer(size: 400 << 20)) == .tooLarge)
        #expect(reason(answer(host: "example.com")) == .untrustedUrl)
    }
}
