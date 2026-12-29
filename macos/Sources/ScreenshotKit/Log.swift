import os

/// Never log what is on the screen: no window titles, recognized text or file names.
public enum Log {
    public static let app = Logger(subsystem: AppIdentity.bundleID, category: "app")
    public static let capture = Logger(subsystem: AppIdentity.bundleID, category: "capture")
    public static let output = Logger(subsystem: AppIdentity.bundleID, category: "output")
    public static let studio = Logger(subsystem: AppIdentity.bundleID, category: "studio")
    public static let updates = Logger(subsystem: AppIdentity.bundleID, category: "updates")
}
