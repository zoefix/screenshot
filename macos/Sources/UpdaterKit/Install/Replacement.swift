import Foundation
import ScreenshotKit

/// The last steps: the app and Studio quit, the new version takes the place of the old one and opens. Whatever fails,
/// the old app is where it was, and running if it was running before.
///
/// Runs in a copy of the updater outside the app, because the original disappears together with the old version.
struct Replacement: Sendable {
    let app: URL
    let workspace: Workspace
    let version: String
    let source: UpdateSource
    let report: EventPrinter

    static let command = "replace"

    /// Turns this process into the copy. The process stays the same for whoever started it, including its output.
    static func takeOver(app: URL, workspace: Workspace, version: String) throws -> Never {
        guard let updater = Bundle.main.executableURL else { throw UpdateError(.unknown, "The updater has no file") }
        let frameworks = updater.appending(path: "../../Frameworks", directoryHint: .isDirectory).standardizedFileURL
        do {
            try copy(updater, to: workspace.updater)
            for target in workspace.libraries {
                let library = frameworks.appending(path: target.lastPathComponent)
                // A program that was built for tests finds the libraries where they were built, or has them in itself.
                if FileManager.default.fileExists(atPath: library.path) { try copy(library, to: target) }
            }
        } catch {
            throw UpdateError(.unknown, "Copying the updater", error)
        }
        let words = [workspace.updater.path, command, "--app", app.path, "--version", version]
        let arguments: [UnsafeMutablePointer<CChar>?] = words.map { strdup($0) } + [nil]
        defer { arguments.forEach { free($0) } }
        execv(workspace.updater.path, arguments)
        throw UpdateError(.unknown, "The copy of the updater did not start: \(errno)")
    }

    /// Writes the file anew: a copy would inherit the app's download mark, and the system would question it.
    private static func copy(_ file: URL, to target: URL) throws {
        try Data(contentsOf: file, options: .alwaysMapped).write(to: target, options: .withoutOverwriting)
        try FileManager.default.setAttributes([.posixPermissions: 0o700], ofItemAtPath: target.path)
    }

    func run() async throws {
        defer { workspace.remove() }
        report(.installing)
        // Anybody could have started this program here, so everything is checked again.
        let installed = try BundleInfo(of: app)
        guard installed.identifier == AppIdentity.bundleID else { throw UpdateError(.unknown, "A different app") }
        let signer = try Signer.current()
        try signer.check(source)
        let candidate = workspace.candidate
        try await candidate.check(isVersion: version, newerThan: installed.version, signedBy: signer)

        let copies = RunningCopies(of: app)
        let wasRunning = copies.isAppRunning
        do {
            try await copies.quit()
            try await exchange(for: candidate, signedBy: signer)
        } catch {
            if wasRunning, !copies.isAppRunning { try? await AppLauncher.open(app) }
            throw error
        }
    }

    private func exchange(for candidate: Candidate, signedBy signer: Signer) async throws {
        let manager = FileManager.default
        do {
            try manager.copyItem(at: app, to: workspace.previousApp)
            _ = try manager.replaceItemAt(app, withItemAt: candidate.app, options: .usingNewMetadataOnly)
        } catch {
            throw UpdateError(.unknown, "Replacing the app", error)
        }
        report(.relaunching)
        // The new version says once that it is new. Tests, which update local builds, must not touch the preferences.
        if signer != .local {
            Preferences.shared[Key.installedUpdate] = version
            CFPreferencesAppSynchronize(AppIdentity.bundleID as CFString)
        }
        do {
            try await AppLauncher.open(app)
        } catch {
            _ = try? manager.replaceItemAt(app, withItemAt: workspace.previousApp, options: .usingNewMetadataOnly)
            throw UpdateError(.unknown, "Opening the new version", error)
        }
    }
}
