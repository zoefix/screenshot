import CScreenshotCore
import Testing
@testable import ScreenshotCore

@Test func headerAndLibraryAgree() {
    #expect(sc_abi_version() == UInt32(SC_ABI_VERSION))
    #expect(!coreVersion().isEmpty)
}
