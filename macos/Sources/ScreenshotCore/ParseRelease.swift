extension ReleaseError: Error {}

/// Reads what GitHub says about the latest release. Throws a `ReleaseError` when there is nothing to offer.
public func parseRelease(json: String, archiveName: String, checksumsName: String) throws -> Release {
    switch readRelease(json: json, archiveName: archiveName, checksumsName: checksumsName) {
    case .accepted(let release): return release
    case .rejected(let reason): throw reason
    }
}
