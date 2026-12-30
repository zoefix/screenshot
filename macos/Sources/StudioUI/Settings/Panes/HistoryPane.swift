import ScreenshotKit
import SwiftUI

struct HistoryPane: View {
    @Environment(Studio.self) private var studio
    @State private var usage: HistoryUsage?

    var body: some View {
        let preferences = studio.preferences, isKept = preferences[Key.keepsHistory]
        Form {
            Section {
                ExplainedToggle(
                    L("history.pane.keep"), note: L("history.pane.keep.note"),
                    isOn: preferences.binding(Key.keepsHistory))
                HistoryLimits { await measure() }
            } footer: {
                Footnote(L("history.pane.redacted"))
            }

            Section {
                ExplainedToggle(
                    L("history.pane.text"), note: L("history.pane.text.note"),
                    isOn: preferences.binding(Key.historyReadsText))
                    .disabled(!isKept)
            }

            Section {
                ExcludedAppRows(key: Key.historyExcludedApps, message: L("history.pane.excluded.message"))
            } header: {
                Text(L("history.pane.excluded"))
            } footer: {
                Footnote(L("history.pane.excluded.note"))
            }

            Section {
                HistoryUsageRow(usage: usage) { await measure() }
                Toggle(L("history.pane.asks"), isOn: preferences.binding(HistoryModel.asksBeforeDeleting))
            }
        }
        .formStyle(.grouped)
        .glides(with: preferences[Key.historyExcludedApps])
        .task { await measure() }
        .onReceive(NotificationCenter.default.publisher(for: NSApplication.didBecomeActiveNotification)) { _ in
            Task { await measure() }
        }
    }

    private func measure() async { usage = await HistoryUsage.measure(studio.captures) }
}

/// How long captures stay, and how much room they may take up.
private struct HistoryLimits: View {
    /// A choice that would remove captures at once. It counts as soon as the user agrees.
    private struct Proposal {
        let days: Int
        let gigabytes: Int
        let count: Int
    }

    /// 0 means that there is no limit.
    private static let offeredDays = [7, 30, 90, 365, 0], offeredGigabytes = [1, 2, 5, 10, 0]

    /// Told when captures have gone.
    let onChange: @MainActor () async -> Void
    @Environment(Studio.self) private var studio
    @State private var proposal: Proposal?

    var body: some View {
        let days = studio.preferences[Key.historyDays], gigabytes = studio.preferences[Key.historyGigabytes]
        Picker(L("history.pane.days"), selection: choice(of: days) { propose($0, gigabytes) }) {
            ForEach(Self.offered(Self.offeredDays, days), id: \.self) { Text(Self.name(ofDays: $0)).tag($0) }
        }
        Picker(L("history.pane.size"), selection: choice(of: gigabytes) { propose(days, $0) }) {
            ForEach(Self.offered(Self.offeredGigabytes, gigabytes), id: \.self) { size in
                Text(size == 0 ? L("history.pane.size.none") : L("history.pane.size.value", size)).tag(size)
            }
        }
        .alert(question, isPresented: isAsking, presenting: proposal) { proposal in
            Button(L("history.delete"), role: .destructive) { Task { await accept(proposal) } }
            Button(L("action.cancel"), role: .cancel) {}
        } message: { _ in
            Text(L("history.pane.limit.note"))
        }
    }

    private var question: String {
        let count = proposal?.count ?? 0
        return count == 1 ? L("history.pane.limit.one") : L("history.pane.limit", count.formatted())
    }

    private var isAsking: Binding<Bool> { Binding { proposal != nil } set: { if !$0 { proposal = nil } } }

    private func choice(of current: Int, _ take: @escaping (Int) -> Void) -> Binding<Int> {
        Binding { current } set: { if $0 != current { take($0) } }
    }

    private func propose(_ days: Int, _ gigabytes: Int) {
        let preferences = studio.preferences
        let isStricter = Self.isStricter(days, than: preferences[Key.historyDays])
            || Self.isStricter(gigabytes, than: preferences[Key.historyGigabytes])
        Task {
            let count = isStricter ? await Self.outdated(studio.captures, days, gigabytes) : 0
            let new = Proposal(days: days, gigabytes: gigabytes, count: count)
            if count == 0 { await accept(new) } else { proposal = new }
        }
    }

    private static func isStricter(_ limit: Int, than other: Int) -> Bool {
        limit != 0 && (other == 0 || limit < other)
    }

    private func accept(_ proposal: Proposal) async {
        let preferences = studio.preferences
        preferences[Key.historyDays] = proposal.days
        preferences[Key.historyGigabytes] = proposal.gigabytes
        guard proposal.count > 0 else { return }
        await Self.clean(studio.captures, proposal.days, proposal.gigabytes)
        await onChange()
    }

    @concurrent
    private nonisolated static func outdated(_ store: CaptureStore, _ days: Int, _ gigabytes: Int) async -> Int {
        store.outdated(olderThanDays: days, largerThanGigabytes: gigabytes).count
    }

    @concurrent
    private nonisolated static func clean(_ store: CaptureStore, _ days: Int, _ gigabytes: Int) async {
        store.clean(olderThanDays: days, largerThanGigabytes: gigabytes)
    }

    /// A value that is not on offer, set by hand, still has to show up.
    private static func offered(_ values: [Int], _ current: Int) -> [Int] {
        values.contains(current) ? values : ([current] + values.dropLast()).sorted() + [0]
    }

    private static func name(ofDays days: Int) -> String {
        switch days {
        case 0: L("history.pane.days.forever")
        case 365: L("history.pane.days.year")
        default: L("history.pane.days.value", days)
        }
    }
}

/// What the history holds, with the ways to look at it and to get rid of it.
private struct HistoryUsageRow: View {
    let usage: HistoryUsage?
    /// Told when captures have gone.
    let onChange: @MainActor () async -> Void
    @Environment(Studio.self) private var studio
    @State private var isAsking = false
    @State private var hasFailed = false

    var body: some View {
        LabeledContent {
            HStack {
                Button(L("history.pane.show")) { studio.show(.history) }
                Button(L("history.pane.deleteAll")) { isAsking = true }.disabled((usage?.count ?? 0) == 0)
            }
        } label: {
            Text(L("history.pane.used"))
            Text(verbatim: summary)
        }
        .alert(L("history.pane.deleteAll.title"), isPresented: $isAsking) {
            Button(L("history.delete"), role: .destructive) { Task { await deleteAll() } }
            Button(L("action.cancel"), role: .cancel) {}
        } message: {
            Text(L("history.pane.deleteAll.note"))
        }
        .background {
            Color.clear.alert(L("history.failed.delete"), isPresented: $hasFailed) {
                Button(L("action.close")) {}
            } message: {
                Text(L("history.failed.delete.note"))
            }
        }
    }

    private var summary: String {
        guard let usage else { return " " }
        let count = usage.count == 1 ? L("history.count.one") : L("history.count", usage.count.formatted())
        return "\(count) · \(usage.bytes.formatted(.byteCount(style: .file, spellsOutZero: false)))"
    }

    private func deleteAll() async {
        let count = usage?.count ?? 0
        for id in await HistoryUsage.identifiers(in: studio.captures) { studio.close(.editor(id)) }
        hasFailed = await !HistoryUsage.deleteAll(in: studio.captures)
        if !hasFailed { Announcement.say(L("access.history.deleted", count)) }
        await onChange()
    }
}
