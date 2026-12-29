import Foundation
import ScreenshotKit
import Security

/// Who signed this program, and therefore who has to have signed the version that replaces it.
enum Signer: Equatable, Sendable {
    case developer(team: String)
    /// A build made on this Mac, signed by nobody.
    case local

    static func current() throws -> Signer {
        var ownCode: SecCode?, ownFile: SecStaticCode?, information: CFDictionary?
        let details = SecCSFlags(rawValue: kSecCSSigningInformation)
        guard SecCodeCopySelf([], &ownCode) == errSecSuccess, let code = ownCode,
              SecCodeCopyStaticCode(code, [], &ownFile) == errSecSuccess, let file = ownFile,
              SecCodeCopySigningInformation(file, details, &information) == errSecSuccess
        else { throw UpdateError(.signature, "The signature of the updater is unreadable") }

        let entry = (information as? [String: Any])?[kSecCodeInfoTeamIdentifier as String]
        guard let team = entry as? String else { return .local }
        // The team becomes part of a requirement, so it must not contain anything else.
        guard team.count == 10, team.allSatisfy({ $0.isASCII && ($0.isUppercase || $0.isNumber) }) else {
            throw UpdateError(.signature, "The updater names no usable team")
        }
        // The file only claims to belong to the team. The system knows whether the running program does.
        let requirement = try compile("anchor apple generic and certificate leaf[subject.OU] = \"\(team)\"")
        let status = SecCodeCheckValidity(code, [], requirement)
        guard status == errSecSuccess else {
            throw UpdateError(.signature, "The signature of the updater is not valid: \(status)")
        }
        return .developer(team: team)
    }

    /// The certificate fields mark Developer ID, the only kind of certificate a release is signed with. The team is
    /// pinned rather than the certificate, which gets renewed.
    var requirement: String {
        let identifier = "identifier \"\(AppIdentity.bundleID)\""
        guard case .developer(let team) = self else { return identifier }
        return """
            \(identifier) and anchor apple generic \
            and certificate 1[field.1.2.840.113635.100.6.2.6] \
            and certificate leaf[field.1.2.840.113635.100.6.1.13] \
            and certificate leaf[subject.OU] = "\(team)"
            """
    }

    /// Without a developer to compare with, anything named like this app would do. So only this Mac may offer updates.
    func check(_ source: UpdateSource) throws {
        if self == .local, !source.isLocal {
            throw UpdateError(.signature, "A local build takes updates only from this Mac")
        }
    }

    /// Checks every file, all architectures and the programs inside, as `codesign --verify --deep --strict` does.
    ///
    /// The system hands the files to other threads and waits for them. Tasks share a few threads, and with all of those
    /// waiting there would be none left for the work. So it waits on a thread of its own.
    func check(_ app: URL) async throws {
        try await withCheckedThrowingContinuation { continuation in
            Thread.detachNewThread { continuation.resume(with: Result { try verify(app) }) }
        }
    }

    private func verify(_ app: URL) throws {
        var bundle: SecStaticCode?
        var status = SecStaticCodeCreateWithPath(app as CFURL, [], &bundle)
        guard status == errSecSuccess, let code = bundle else {
            throw UpdateError(.signature, "The new version is not signed: \(status)")
        }
        let flags = kSecCSCheckAllArchitectures | kSecCSCheckNestedCode | kSecCSStrictValidate
            | kSecCSRestrictSymlinks | kSecCSRestrictSidebandData
        status = SecStaticCodeCheckValidity(code, SecCSFlags(rawValue: flags), try Self.compile(requirement))
        guard status == errSecSuccess else {
            throw UpdateError(.signature, "The signature of the new version is not acceptable: \(status)")
        }
    }

    private static func compile(_ text: String) throws -> SecRequirement {
        var compiled: SecRequirement?
        let status = SecRequirementCreateWithString(text as CFString, [], &compiled)
        guard status == errSecSuccess, let requirement = compiled else {
            throw UpdateError(.signature, "The requirement is not valid: \(status)")
        }
        return requirement
    }
}
