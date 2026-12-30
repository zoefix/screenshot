// swift-tools-version: 6.2
import PackageDescription

/// Written by `scripts/build-core.sh`, which has to run before the first `swift build`.
let coreDirectory = Context.packageDirectory + "/.core"

let interface: [SwiftSetting] = [.defaultIsolation(MainActor.self)]

let package = Package(
    name: "Screenshot",
    defaultLocalization: "en",
    platforms: [.macOS(.v26)],
    products: [
        .executable(name: "Screenshot", targets: ["Screenshot"]),
        .executable(name: "ScreenshotStudio", targets: ["ScreenshotStudio"]),
        .executable(name: "ScreenshotUpdater", targets: ["ScreenshotUpdater"]),
        .executable(name: "Encoder", targets: ["Encoder"]),
        .executable(name: "Reader", targets: ["Reader"]),
        .executable(name: "Recorder", targets: ["Recorder"]),
        .executable(name: "Controls", targets: ["Controls"]),
    ],
    targets: [
        // The shared Rust core.
        .systemLibrary(name: "CScreenshotCore", path: "Sources/CScreenshotCore"),
        .systemLibrary(name: "screenshot_coreFFI", path: ".core/uniffi"),
        .target(
            name: "ScreenshotCore",
            dependencies: ["CScreenshotCore", "screenshot_coreFFI"],
            path: "Sources/ScreenshotCore",
            // `build-app.sh` replaces the path by that of the library in the app.
            linkerSettings: [.unsafeFlags(["-L\(coreDirectory)/lib", "-Xlinker", "-rpath", "-Xlinker", "\(coreDirectory)/lib"])]
        ),

        // Shared by every process: preferences, texts, links between processes.
        .target(name: "ScreenshotKit", dependencies: ["ScreenshotCore"], path: "Sources/ScreenshotKit"),

        // Drawing marks on an image, in the selection and in the editor. AppKit only, because the resident app uses it.
        .target(name: "Canvas", dependencies: ["ScreenshotKit", "ScreenshotCore"], path: "Sources/Canvas", swiftSettings: interface),

        // Writes translations where the original text was, in the font of the system.
        .target(name: "Lettering", dependencies: ["ScreenshotCore"], path: "Sources/Lettering"),

        // From pixels to a finished file, for the resident app and the editor.
        .target(name: "Export", dependencies: ["Canvas", "ScreenshotKit", "ScreenshotCore"], path: "Sources/Export"),

        // The resident app. AppKit only: SwiftUI would stay in memory for good.
        .target(
            name: "ScreenshotAgent",
            dependencies: ["Canvas", "Export", "ScreenshotKit", "ScreenshotCore"],
            path: "Sources/ScreenshotAgent",
            swiftSettings: interface
        ),
        .executableTarget(name: "Screenshot", dependencies: ["ScreenshotAgent"], path: "Sources/Screenshot", swiftSettings: interface),

        // Settings, onboarding and updates. Quits when its last window closes.
        .target(name: "StudioUI", dependencies: ["Canvas", "EncoderKit", "Export", "MovieKit", "ScreenshotKit", "ScreenshotCore"], path: "Sources/StudioUI", swiftSettings: interface),
        .executableTarget(name: "ScreenshotStudio", dependencies: ["StudioUI"], path: "Sources/ScreenshotStudio", swiftSettings: interface),

        // Checks for, downloads and installs updates. Runs only while it has something to do.
        .target(name: "UpdaterKit", dependencies: ["ScreenshotKit", "ScreenshotCore"], path: "Sources/UpdaterKit"),
        .executableTarget(name: "ScreenshotUpdater", dependencies: ["UpdaterKit"], path: "Sources/ScreenshotUpdater"),

        // Cuts, converts and compresses recordings. Never part of the resident app, because AVFoundation would stay in it.
        .target(name: "MovieKit", dependencies: ["ScreenshotKit", "ScreenshotCore"], path: "Sources/MovieKit"),

        // Writes every format other than PNG in a process of its own.
        .target(name: "EncoderKit", dependencies: ["MovieKit", "ScreenshotKit", "ScreenshotCore"], path: "Sources/EncoderKit"),
        .executableTarget(name: "Encoder", dependencies: ["EncoderKit"], path: "Sources/Encoder"),

        // Reads text and codes and translates pictures in a process of its own, because the system's models stay in memory until
        // it ends.
        .target(name: "ReaderKit", dependencies: ["Lettering", "ScreenshotKit", "ScreenshotCore"], path: "Sources/ReaderKit"),
        .executableTarget(name: "Reader", dependencies: ["ReaderKit"], path: "Sources/Reader"),

        // Records the screen in a process of its own, whose buffers are gone with the recording.
        .target(name: "RecorderKit", dependencies: ["MovieKit", "ScreenshotKit"], path: "Sources/RecorderKit"),
        .executableTarget(name: "Recorder", dependencies: ["RecorderKit"], path: "Sources/Recorder"),

        // What Shortcuts, Spotlight and Control Center offer. It has nothing of the app in it and only opens its addresses. The system
        // starts it as an extension, and that begins elsewhere than a program.
        .executableTarget(name: "Controls", path: "Sources/Controls", linkerSettings: [.unsafeFlags(["-Xlinker", "-e", "-Xlinker", "_NSExtensionMain"])]),

        // Development only: memory and interface checks that need no screen recording permission.
        .executableTarget(
            name: "ScreenshotProbe",
            dependencies: ["Canvas", "ScreenshotAgent", "StudioUI", "EncoderKit", "ReaderKit"],
            path: "Sources/ScreenshotProbe",
            swiftSettings: interface
        ),

        .testTarget(name: "ScreenshotCoreTests", dependencies: ["ScreenshotCore"], path: "Tests/ScreenshotCoreTests"),
        .testTarget(name: "ScreenshotKitTests", dependencies: ["ScreenshotKit"], path: "Tests/ScreenshotKitTests"),
        .testTarget(
            name: "ScreenshotAgentTests",
            dependencies: ["ScreenshotAgent"],
            path: "Tests/ScreenshotAgentTests",
            swiftSettings: interface
        ),
        .testTarget(name: "StudioUITests", dependencies: ["StudioUI"], path: "Tests/StudioUITests", swiftSettings: interface),
        .testTarget(name: "UpdaterKitTests", dependencies: ["UpdaterKit"], path: "Tests/UpdaterKitTests"),
        .testTarget(name: "EncoderKitTests", dependencies: ["EncoderKit"], path: "Tests/EncoderKitTests"),
        .testTarget(name: "ReaderKitTests", dependencies: ["ReaderKit"], path: "Tests/ReaderKitTests"),
        .testTarget(name: "LetteringTests", dependencies: ["Lettering"], path: "Tests/LetteringTests"),
        .testTarget(name: "MovieKitTests", dependencies: ["MovieKit"], path: "Tests/MovieKitTests"),
        .testTarget(name: "RecorderKitTests", dependencies: ["RecorderKit"], path: "Tests/RecorderKitTests"),
        .testTarget(name: "ExportTests", dependencies: ["Export"], path: "Tests/ExportTests"),
        .testTarget(name: "CanvasTests", dependencies: ["Canvas"], path: "Tests/CanvasTests", swiftSettings: interface),
    ]
)
