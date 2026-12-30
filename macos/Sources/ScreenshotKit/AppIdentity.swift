import Foundation

/// Names every process of the app agrees on.
public enum AppIdentity {
    public static let name = "Screenshot"
    public static let bundleID = "io.github.zoefix.screenshot"
    public static let studioBundleID = "io.github.zoefix.screenshot.studio"
    public static let encoderBundleID = "io.github.zoefix.screenshot.encoder"
    public static let readerBundleID = "io.github.zoefix.screenshot.reader"
    public static let recorderBundleID = "io.github.zoefix.screenshot.recorder"
    public static let repository = "zoefix/screenshot"
    public static let repositoryURL = URL(string: "https://github.com/zoefix/screenshot")!

    /// The outer `Screenshot.app`, whichever process inside it asks. Outside a bundle (tests, `swift run`) this is the
    /// main bundle.
    public static let appBundle: Bundle = {
        var url = Bundle.main.bundleURL
        while url.pathComponents.count > 1 {
            if url.pathExtension == "app", let bundle = Bundle(url: url), bundle.bundleIdentifier == bundleID {
                return bundle
            }
            url.deleteLastPathComponent()
        }
        return .main
    }()

    public static var version: String {
        appBundle.infoDictionary?["CFBundleShortVersionString"] as? String ?? "0.0.0"
    }

    /// Local builds carry no version and only look for updates when asked to.
    public static var isDevelopmentBuild: Bool { version == "0.0.0" }
}
