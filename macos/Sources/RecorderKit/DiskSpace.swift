import Foundation

/// A full disk harms everything else on the Mac, too, so nothing is written any more before it comes to that.
enum DiskSpace {
    /// What has to stay free, in bytes.
    private static let reserve: UInt64 = 500 << 20

    static func isShort(at folder: URL) -> Bool {
        var status = statfs()
        guard statfs(folder.path, &status) == 0 else { return false }
        // Some file systems claim to be endless.
        let (free, isEndless) = UInt64(status.f_bavail).multipliedReportingOverflow(by: UInt64(status.f_bsize))
        return !isEndless && free <= reserve
    }
}
