import AppKit
import ScreenshotKit
import SwiftUI

struct SaveFolderRow: View {
    @Environment(Studio.self) private var studio
    @State private var isMissing = false
    @State private var isRefused = false
    @State private var refusedName = ""

    var body: some View {
        LabeledContent {
            HStack {
                Text(folder.displayPath)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                    .truncationMode(.middle)
                    .help(folder.url.path)
                if !folder.isDefault {
                    Button(L("studio.capture.folder.reset")) { studio.preferences.reset(Key.saveFolder) }
                }
                Button(L("studio.capture.folder.choose")) { choose() }
            }
        } label: {
            VStack(alignment: .leading, spacing: 3) {
                Text(L("studio.capture.folder"))
                if isMissing { Notice(L("studio.capture.folder.missing")) }
            }
        }
        .glides(with: isMissing)
        .onChange(of: folder, initial: true) { isMissing = folder.isMissing }
        .onReceive(NotificationCenter.default.publisher(for: NSApplication.didBecomeActiveNotification)) { _ in
            isMissing = folder.isMissing
        }
        .alert(L("studio.capture.folder.locked", refusedName), isPresented: $isRefused) {
            Button(L("action.close")) {}
        } message: {
            Text(L("studio.capture.folder.locked.note"))
        }
    }

    private var folder: SaveFolder { SaveFolder(path: studio.preferences[Key.saveFolder]) }

    private func choose() {
        let panel = NSOpenPanel()
        panel.canChooseFiles = false
        panel.canChooseDirectories = true
        panel.canCreateDirectories = true
        panel.message = L("studio.capture.folder.message")
        panel.prompt = L("studio.capture.folder.use")
        if !folder.isMissing { panel.directoryURL = folder.url }
        let answered = { (answer: NSApplication.ModalResponse) in
            if answer == .OK, let url = panel.url { take(url) }
        }
        if let window = NSApp.keyWindow {
            panel.beginSheetModal(for: window, completionHandler: answered)
        } else {
            panel.begin(completionHandler: answered)
        }
    }

    private func take(_ url: URL) {
        if let path = SaveFolder.path(for: url) {
            studio.preferences[Key.saveFolder] = path
        } else {
            refusedName = url.lastPathComponent
            isRefused = true
        }
    }
}
