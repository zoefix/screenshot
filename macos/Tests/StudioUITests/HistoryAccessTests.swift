import AppKit
import ScreenshotKit
import Testing
@testable import StudioUI

/// The history for those who have no mouse, or do not see it.
@Suite struct HistoryAccessTests {
    private let history = TemporaryHistory()

    @Test func hintsNameTheKey() throws {
        let bar = HistoryToolbar(HistoryModel(history.studio))
        func hint(_ identifier: String) throws -> String? {
            let item = bar.toolbar(bar.toolbar, itemForItemIdentifier: NSToolbarItem.Identifier(identifier), willBeInsertedIntoToolbar: true)
            return try #require(item).toolTip
        }
        #expect(try hint("back") == "history.back (esc)" && hint("search") == "history.find (⌘F)")
        #expect(try hint("copy") == "action.copy (⌘C)" && hint("save") == "action.save (⌘S)" && hint("edit") == "studio.menu.edit (↩)")
        #expect(try hint("read") == "history.read (O)" && hint("translate") == "selection.translate (T)" && hint("delete") == "history.delete (⌫)")
    }

    @Test func aCellSaysWhatItIsAndWhatCanBeDone() throws {
        let entry = try history.add("Notes"), cell = HistoryCell()
        cell.describe(entry, HistoryDates())
        #expect(cell.accessibilityLabel()?.contains("Notes") == true && cell.accessibilityHelp() == "access.history.help")
        var done: [HistoryAction] = []
        cell.onAction = { done.append($0) }
        let actions = try #require(cell.accessibilityCustomActions())
        for action in actions { #expect(action.handler?() == true) }
        // All that is about a single capture.
        #expect(done == [.edit, .copy, .read, .translate, .save, .reveal, .delete] && done.allSatisfy { $0.amounts.contains(1) })
        #expect(cell.accessibilityPerformPress() && done.last == .preview)
        cell.isChosen = true
        #expect(cell.isAccessibilitySelected())
    }

    @Test func daysAreHeadings() {
        let header = HistoryHeader(frame: CGRect(x: 0, y: 0, width: 200, height: 40))
        header.title = "Today"
        #expect(header.accessibilityRole()?.rawValue == "AXHeading" && header.accessibilityLabel() == "Today")
    }

    @Test func whatIsGoneIsSaid() async throws {
        let ids = try [history.add("Notes").id, history.add("Safari").id], model = HistoryModel(history.studio), ear = Ear()
        await model.take(.everything)
        await ear.listen {
            model.select(Set(ids))
            model.delete(model.selected)
            await model.finish()
        }
        #expect(ear.words == ["access.history.deleted"])
    }

    /// With text in it there is something to be found in the picture.
    @Test func theLargePictureHasAllActions() async throws {
        let entry = try history.add("Notes"), model = HistoryModel(history.studio)
        await model.take(.everything)
        model.select([entry.id])
        model.view()
        let page = HistoryPage(model), ear = Ear()
        ear.listen { page.describe(entry) }
        #expect(ear.words.count == 1 && ear.words.first == page.accessibilityLabel())
        #expect(page.accessibilityRole() == .image)
        let names = try #require(page.accessibilityCustomActions()).map(\.name)
        #expect(names.contains("studio.menu.edit") && names.contains("history.read") && names.contains("history.delete"))
    }
}

@Suite struct StudioAccessTests {
    private let temporary = TemporaryPreferences()

    @Test func shortcutsAreCalledByTheNamesOfTheirKeys() {
        #expect(HotKey(keyCode: 36, modifiers: [.command, .shift]).spokenText == "Shift Command Return")
        #expect(HotKey(keyCode: 96, modifiers: []).spokenText == "F5")
        let arrows = SelectionKey.all.first { $0.meaning == "studio.keys.resize" }
        #expect(arrows?.spokenText == "Command access.key.arrows, studio.keys.resize")
        #expect(Set(SelectionKey.all.map(\.id)).count == SelectionKey.all.count)
    }

    /// Two windows may show the same, and it is said once.
    @Test func theOutcomeOfACheckIsSaid() async {
        let ear = Ear(), release = ReleaseInfo.sample("2.0.0")
        let outcomes: [(events: [UpdateEvent], words: String)] = [
            ([.checking, .upToDate], "studio.updates.latest"), ([.checking, .available(release)], "studio.updates.offer"),
            ([.checking, .failed(.offline, detail: "")], "studio.updates.checkFailed update.failed.offline"),
            ([.checking], "studio.updates.checkFailed update.failed.unknown"),
        ]
        for outcome in outcomes {
            let preferences = TemporaryPreferences()
            let model = UpdateModel(preferences: preferences.model, service: ScriptedUpdates(checks: outcome.events), currentVersion: "1.0.0")
            await ear.listen {
                model.check()
                #expect(await eventually { !model.phase.isBusy })
            }
            #expect(ear.empty() == [outcome.words])
        }
    }

    @Test func onlyWhatTheUserWaitsForIsSaid() async {
        temporary.model[Key.translateEngine] = .cloud
        ModelConsent(temporary.store).add("api.openai.com")
        let ear = Ear(), desk = ScriptedDesk(), setup = ModelSetup(preferences: temporary.model, desk: desk)
        await ear.listen {
            setup.key = "sk-1"
            setup.connect()
            await setup.settle()
        }
        #expect(ear.empty() == ["translation.state.ready"])
        // The settings are opened another time.
        let again = ModelSetup(preferences: temporary.model, desk: desk)
        await ear.listen {
            again.open()
            await again.settle()
        }
        #expect(again.state == .ready && ear.empty().isEmpty)
        let refused = ModelSetup(preferences: temporary.model, desk: ScriptedDesk { _ in ModelCheck(problem: .badKey) })
        await ear.listen {
            refused.key = "sk-2"
            refused.connect()
            await refused.settle()
        }
        #expect(ear.empty() == ["translation.problem.badKey"])
    }
}
