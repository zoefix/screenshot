import ScreenshotKit
import Testing
@testable import StudioUI

@Suite struct OnboardingModelTests {
    private let temporary = TemporaryPreferences()
    private let outbox = Outbox()

    private func makeModel(needsManualAdd: Bool = false, openSettings: @escaping () -> Void = {}) -> OnboardingModel {
        OnboardingModel(
            preferences: temporary.model, send: outbox.send, needsManualAdd: needsManualAdd, openSettings: openSettings)
    }

    @Test func beginsWithThePermission() {
        let model = makeModel()
        model.resume()
        #expect(model.step == .permission)
        #expect(outbox.commands == [.refreshPermission])
    }

    @Test func asksTheSystemAndOpensItsSettings() {
        var opened = 0
        let model = makeModel { opened += 1 }
        model.askForPermission()
        #expect(outbox.commands == [.requestPermission])
        #expect(opened == 1 && model.hasAsked)
    }

    @Test func offersHelpTenSecondsAfterAsking() {
        let model = makeModel()
        for _ in 0..<20 { model.look() }
        #expect(!model.showsHelp)
        model.askForPermission()
        for _ in 0..<9 { model.look() }
        #expect(!model.showsHelp)
        model.look()
        #expect(model.showsHelp && model.isStuck)
        temporary.model[Key.screenPermission] = true
        #expect(!model.showsHelp && !model.isStuck)
    }

    @Test func helpsAtOnceWhereTheSystemListsNoApps() {
        #expect(makeModel(needsManualAdd: true).showsHelp)
        temporary.model[Key.screenPermission] = true
        #expect(!makeModel(needsManualAdd: true).showsHelp)
    }

    @Test func thePermissionNeedsAFreshStartOfTheApp() {
        let model = makeModel()
        temporary.model[Key.screenPermission] = true
        model.permissionArrived()
        #expect(outbox.empty() == [.relaunch])
        model.advance()
        #expect(model.step == .shortcuts)
        model.permissionArrived()
        #expect(outbox.commands.isEmpty)
    }

    @Test func skipsAPermissionThatIsAlreadyThere() {
        temporary.model[Key.screenPermission] = true
        let model = makeModel()
        model.resume()
        #expect(model.step == .shortcuts)
    }

    @Test func returnsToALostPermission() {
        temporary.model[Key.screenPermission] = true
        let model = makeModel()
        model.resume()
        model.advance()
        #expect(model.step == .practice)
        temporary.model[Key.screenPermission] = false
        model.resume()
        #expect(model.step == .permission)
    }

    @Test func whoComesBackOnlyForThePermissionIsDoneAfterIt() {
        temporary.model[Key.onboardingDone] = true
        let model = makeModel()
        model.resume()
        #expect(model.step == .permission && !model.isDone)
        temporary.model[Key.screenPermission] = true
        model.resume()
        #expect(model.isDone)
    }

    @Test func aScreenshotCompletesThePractice() {
        temporary.model[Key.screenPermission] = true
        temporary.model[Key.practiceCaptures] = 4
        let model = makeModel()
        model.resume()
        model.advance()
        #expect(!model.hasPractised && !model.isDone)
        temporary.model[Key.practiceCaptures] = 5
        #expect(model.hasPractised && model.isDone)
        #expect(!temporary.store[Key.onboardingDone])
        model.finish()
        #expect(temporary.store[Key.onboardingDone])
    }

    @Test func thePracticeCanBeSkippedAndLeft() {
        temporary.model[Key.screenPermission] = true
        let model = makeModel()
        model.resume()
        model.advance()
        model.goBack()
        #expect(model.step == .shortcuts)
        model.advance()
        model.advance()
        #expect(model.isDone && !model.hasPractised)
    }

    @Test func namesAShortcutThatWorks() {
        let model = makeModel()
        #expect(model.practiceShortcut == Key.captureShortcut.defaultValue)
        temporary.model[Key.captureShortcut] = nil
        #expect(model.practiceShortcut == nil)
        temporary.model[Key.replaceSystemShortcuts] = true
        #expect(model.practiceShortcut == ShortcutConflicts.systemArea)
    }
}
