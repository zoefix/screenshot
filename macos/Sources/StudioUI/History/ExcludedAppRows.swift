import AppKit
import ScreenshotKit
import SwiftUI
import UniformTypeIdentifiers

/// Apps that are left out of something, and the ways to add one.
struct ExcludedAppRows: View {
    /// Where they are stored, as `ExcludedApps` writes them.
    let key: ScreenshotKit.PreferenceKey<String>
    /// What the user is asked in the dialog that shows the applications.
    let message: String
    @Environment(Studio.self) private var studio
    @State private var running: [InstalledApp] = []

    var body: some View {
        let identifiers = list.identifiers
        if identifiers.isEmpty { Text(L("history.pane.excluded.none")).foregroundStyle(.secondary) }
        ForEach(identifiers, id: \.self) { identifier in
            ExcludedAppRow(app: InstalledApp(identifier)) { change { $0.remove(identifier) } }
        }
        HStack {
            Spacer()
            Menu(L("history.pane.excluded.add")) {
                ForEach(running.filter { !list.contains($0.id) }) { app in
                    Button { change { $0.add(app.id) } } label: {
                        Label { Text(app.name) } icon: { Image(nsImage: app.icon(side: 16)) }
                    }
                }
                Divider()
                Button(L("history.pane.excluded.choose")) { choose() }
            }
            .fixedSize()
        }
        .onAppear { running = InstalledApp.running() }
        // Whoever misses an app here opens it and comes back.
        .onReceive(NotificationCenter.default.publisher(for: NSApplication.didBecomeActiveNotification)) { _ in
            running = InstalledApp.running()
        }
    }

    private var list: ExcludedApps { ExcludedApps(studio.preferences[key]) }

    private func change(_ work: (inout ExcludedApps) -> Void) {
        var list = list
        work(&list)
        studio.preferences[key] = list.text
    }

    private func choose() {
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [.applicationBundle]
        panel.allowsMultipleSelection = true
        panel.directoryURL = URL(filePath: "/Applications", directoryHint: .isDirectory)
        panel.message = message
        panel.prompt = L("history.pane.excluded.add.confirm")
        let answered = { (answer: NSApplication.ModalResponse) -> Void in
            guard answer == .OK else { return }
            let identifiers = panel.urls.compactMap { Bundle(url: $0)?.bundleIdentifier }
            change { list in for identifier in identifiers { list.add(identifier) } }
        }
        if let window = NSApp.keyWindow {
            panel.beginSheetModal(for: window, completionHandler: answered)
        } else {
            panel.begin(completionHandler: answered)
        }
    }
}

private struct ExcludedAppRow: View {
    let app: InstalledApp
    let remove: () -> Void

    var body: some View {
        HStack(spacing: 8) {
            Image(nsImage: app.icon(side: 20)).accessibilityHidden(true)
            Text(app.name).lineLimit(1).truncationMode(.middle).help(app.id)
            Spacer()
            Button(action: remove) {
                Image(systemName: "minus.circle.fill")
                    .font(.system(size: 13.5))
                    .foregroundStyle(.secondary)
                    .frame(width: 24, height: 24)
                    .contentShape(.rect)
            }
            .buttonStyle(.plain)
            .help(L("history.pane.excluded.remove", app.name))
            .accessibilityLabel(L("history.pane.excluded.remove", app.name))
        }
    }
}

/// An app the way the user knows it.
struct InstalledApp: Identifiable {
    /// The bundle identifier.
    let id: String
    let name: String
    private let picture: NSImage

    /// An app that is not on this Mac any more keeps at least its identifier.
    init(_ identifier: String) {
        id = identifier
        let workspace = NSWorkspace.shared, place = workspace.urlForApplication(withBundleIdentifier: identifier)
        name = place.map { FileManager.default.displayName(atPath: $0.path).withoutSuffix(".app") } ?? identifier
        picture = place.map { workspace.icon(forFile: $0.path) } ?? workspace.icon(for: .applicationBundle)
    }

    func icon(side: CGFloat) -> NSImage {
        let copy = picture.copy() as? NSImage ?? picture
        copy.size = CGSize(width: side, height: side)
        return copy
    }

    /// Those with windows, except for this one, whose windows are in no capture anyway.
    static func running() -> [InstalledApp] {
        let own = [AppIdentity.bundleID, AppIdentity.studioBundleID]
        let identifiers = NSWorkspace.shared.runningApplications.compactMap { app in
            app.activationPolicy == .regular ? app.bundleIdentifier : nil
        }
        return Set(identifiers).subtracting(own).map { InstalledApp($0) }.sorted {
            $0.name.localizedStandardCompare($1.name) == .orderedAscending
        }
    }
}

private extension String {
    /// The Finder shows the names of apps like that if the user wants to see all extensions.
    func withoutSuffix(_ suffix: String) -> String { hasSuffix(suffix) ? String(dropLast(suffix.count)) : self }
}
