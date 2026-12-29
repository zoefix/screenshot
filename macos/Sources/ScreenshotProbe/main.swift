import AppKit

setvbuf(stdout, nil, _IONBF, 0)
let arguments = CommandLine.arguments
let app = NSApplication.shared
app.setActivationPolicy(.accessory)

Task { @MainActor in
    switch arguments.dropFirst().first {
    case "memory":
        let rounds = arguments.count > 2 ? Int(arguments[2]) ?? 200 : 200
        exit(await MemoryCheck().run(rounds: max(1, rounds)) ? 0 : 1)
    case "budget":
        await MemoryCheck().explain()
        exit(0)
    case "pictures" where arguments.count > 2:
        do {
            let folder = URL(filePath: arguments[2], directoryHint: .isDirectory)
            try await PictureCheck(folder: folder).run()
            try await StudioCheck(folder: folder).run()
            exit(0)
        } catch {
            print("failed:", error)
            exit(1)
        }
    default:
        print("usage: ScreenshotProbe memory [rounds] | budget | pictures <folder>")
        exit(2)
    }
}
app.run()
