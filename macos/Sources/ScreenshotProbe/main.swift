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
    case "history":
        do {
            exit(try await HistoryCheck().run(count: arguments.count > 2 ? Int(arguments[2]) ?? 5000 : 5000) ? 0 : 1)
        } catch {
            print("failed:", error)
            exit(1)
        }
    case "reading" where arguments.count > 2:
        do {
            let files = arguments.dropFirst(2).filter { $0.contains(".") }.map { URL(filePath: $0) }
            try await ReadingCheck(files: files, isLoud: arguments.contains("loud")).run(rounds: 4)
            exit(0)
        } catch {
            print("failed:", error)
            exit(1)
        }
    case "translation" where arguments.count > 2:
        do {
            let folder = URL(filePath: arguments[2], directoryHint: .isDirectory)
            exit(try await TranslationCheck(folder: folder, isLoud: arguments.contains("loud"), only: arguments).run() ? 0 : 1)
        } catch {
            print("failed:", error)
            exit(1)
        }
    case "marks" where arguments.count > 2:
        do {
            try MarksCheck(folder: URL(filePath: arguments[2], directoryHint: .isDirectory)).run()
            exit(0)
        } catch {
            print("failed:", error)
            exit(1)
        }
    case "service" where arguments.count > 4:
        do {
            guard let check = ServiceCheck(folder: URL(filePath: arguments[2], directoryHint: .isDirectory), Array(arguments.dropFirst(3))) else {
                print("There is no such service.")
                exit(2)
            }
            exit(try await check.run() ? 0 : 1)
        } catch {
            print("failed:", error)
            exit(1)
        }
    case "pictures" where arguments.count > 2:
        do {
            let folder = URL(filePath: arguments[2], directoryHint: .isDirectory)
            // One of them alone, for a quick look.
            let part = arguments.dropFirst(3).first { !$0.hasPrefix("-") && !$0.hasPrefix("(") }
            if part == nil || part == "app" { try await PictureCheck(folder: folder).run() }
            if part == nil || part == "work" { try await WorkplaceCheck(folder: folder).run() }
            if part == nil || part == "recording" { try await RecordingCheck(folder: folder).run() }
            if part == nil || part == "studio" || part == "models" { try await StudioCheck(folder: folder).run(isQuick: part == "models") }
            exit(0)
        } catch {
            print("failed:", error)
            exit(1)
        }
    default:
        print("usage: ScreenshotProbe memory [rounds] | budget | history [captures] | reading <texts>... [loud] | translation <folder> [loud] [scenes]...")
        print("       | marks <folder>")
        print("       | pictures <folder> [app | work | recording | studio | models]")
        print("       | service <folder> <service> <model> [protocol] [effort] [scenes]...   with the key in the file $SCREENSHOT_KEY_FILE")
        exit(2)
    }
}
app.run()
