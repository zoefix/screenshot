import ScreenshotKit
import SwiftUI
import Testing
@testable import StudioUI

/// The switch for long captures that scroll by themselves, and the permission that comes with it.
@Suite struct ScrollingSettingsTests {
    private let history = TemporaryHistory()
    private var studio: Studio { history.studio }

    /// Off is off: that needs nothing from the system.
    @Test func onlySwitchingItOnAsksForThePermission() {
        let toggle = studio.scrollsItself
        #expect(!toggle.wrappedValue)
        toggle.wrappedValue = true
        #expect(toggle.wrappedValue && history.outbox.commands == [.requestScrolling])
        toggle.wrappedValue = false
        #expect(!toggle.wrappedValue && history.outbox.commands == [.requestScrolling])
    }

    @Test func aMissingPermissionOnlyMattersWhileItIsOn() {
        studio.preferences[Key.scrollPermission] = .denied
        #expect(!studio.lacksScrolling)
        studio.preferences[Key.scrollsItself] = true
        #expect(studio.lacksScrolling)
        for answer in [AskedPermission.granted, .unknown] {
            studio.preferences[Key.scrollPermission] = answer
            #expect(!studio.lacksScrolling)
        }
    }

    @Test func nobodyLooksForAPermissionThatNobodyNeeds() {
        studio.lookAfterScrolling()
        #expect(history.outbox.commands.isEmpty)
        studio.preferences[Key.scrollsItself] = true
        studio.lookAfterScrolling()
        #expect(history.outbox.commands == [.refreshScrolling])
    }

    /// The code puts these keys together, so nobody else would miss them.
    @Test func everyPaneAndEveryEndingHasAText() throws {
        let texts = try Texts.load()
        let panes = ["accessibility", "devices", "override"].map { "permission.control." + $0 }
        let endings = ["end", "stuck", "lost", "covered", "paused"].map { "scroll.stopped." + $0 }
        for key in panes + endings {
            for language in ["zh-Hant", "zh-Hans", "en", "ja"] {
                #expect(texts[key]?[language]?.isEmpty == false, "\(key) in \(language)")
            }
        }
    }
}
