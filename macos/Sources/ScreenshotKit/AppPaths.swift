import Foundation

public enum AppPaths {
    /// History and other data worth keeping. Readable by the user only.
    public static var support: URL { privateFolder(.applicationSupportDirectory, AppIdentity.name) }

    /// The captures of the history, a folder for each.
    public static var captures: URL { privateFolder(.applicationSupportDirectory, AppIdentity.name + "/Captures") }

    /// The user's own pictures behind images. `BackdropPictures` knows its way around in there.
    public static var backdrops: URL { privateFolder(.applicationSupportDirectory, AppIdentity.name + "/Backdrops") }

    /// Images from elsewhere on their way to the encoder service, which decodes them.
    public static var imports: URL { privateFolder(.cachesDirectory, AppIdentity.bundleID + "/Imports") }

    /// Full-size images behind the thumbnails that are still on screen.
    public static var recent: URL { privateFolder(.cachesDirectory, AppIdentity.bundleID + "/Recent") }

    /// Pictures needs no extra permission, unlike the desktop and the documents folder.
    public static var defaultSaveFolder: URL {
        URL.picturesDirectory.appending(path: "Screenshots", directoryHint: .isDirectory)
    }

    /// The notices of the open source software in the app. Nil outside of a bundle.
    public static var acknowledgements: URL? {
        AppIdentity.appBundle.url(forResource: "Acknowledgements", withExtension: "txt")
    }

    public static var studioApp: URL {
        AppIdentity.appBundle.bundleURL.appending(path: "Contents/Helpers/Screenshot Studio.app", directoryHint: .isDirectory)
    }

    /// The resident app itself, for what only it may do.
    public static var agent: URL { AppIdentity.appBundle.bundleURL.appending(path: "Contents/MacOS/Screenshot") }

    /// The program behind the reader service, for whoever cannot reach the service.
    public static var reader: URL {
        AppIdentity.appBundle.bundleURL.appending(path: "Contents/XPCServices/Reader.xpc/Contents/MacOS/Reader")
    }

    /// The program that asks the assistants on this Mac.
    public static var assistants: URL {
        AppIdentity.appBundle.bundleURL.appending(path: "Contents/Helpers/screenshot-assistants")
    }

    public static var updater: URL {
        AppIdentity.appBundle.bundleURL.appending(path: "Contents/Helpers/screenshot-updater")
    }

    private static func privateFolder(_ base: FileManager.SearchPathDirectory, _ path: String) -> URL {
        let manager = FileManager.default
        let folder = manager.urls(for: base, in: .userDomainMask)[0].appending(path: path, directoryHint: .isDirectory)
        try? manager.createDirectory(at: folder, withIntermediateDirectories: true, attributes: [.posixPermissions: 0o700])
        return folder
    }
}
