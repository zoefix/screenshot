import Foundation
import Testing
@testable import ScreenshotKit

/// What the processes agree on for captures that scroll by themselves.
@Suite struct ScrollingMessagesTests {
    @Test(arguments: [AgentCommand.requestScrolling, .refreshScrolling]) func commands(command: AgentCommand) {
        #expect(!command.text.isEmpty && AgentCommand(text: command.text) == command)
    }

    /// Nobody has asked for anything before the user wants it.
    @Test func itIsOffAndNobodyHasAsked() {
        let preferences = TemporaryPreferences()
        #expect(!preferences.store[Key.scrollsItself] && preferences.store[Key.scrollPermission] == .unknown)
        preferences.store[Key.scrollPermission] = .granted
        #expect(preferences.store[Key.scrollPermission] == .granted)
    }

    /// The system has given the pane another name twice within a year.
    @Test(arguments: [
        ([26, 0], "accessibility"), ([26, 5], "accessibility"), ([27, 0], "devices"), ([27, 2], "devices"), ([27, 3], "override"),
        ([28, 0], "override"),
    ])
    func thePaneHasTheNameThatTheSystemUses(version: [Int], name: String) {
        #expect(SystemSettings.control(in: OperatingSystemVersion(majorVersion: version[0], minorVersion: version[1], patchVersion: 0)) == name)
    }
}
