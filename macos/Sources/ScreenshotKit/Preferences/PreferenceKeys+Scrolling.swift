extension Key {
    /// Whether macOS lets the resident app turn the wheel, for long captures that scroll by themselves. Published by that app.
    public static let scrollPermission = PreferenceKey("state.scrollPermission", AskedPermission.unknown)
}
