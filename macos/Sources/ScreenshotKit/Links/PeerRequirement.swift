import Foundation
import Security

/// The code signing requirement one process of the app demands from another.
public enum PeerRequirement {
    /// Signed by the same developer as this process. Local builds have no developer; there only the identifier counts.
    public static func text(for identifier: String) -> String {
        guard let team = teamID else { return "identifier \"\(identifier)\"" }
        return "identifier \"\(identifier)\" and anchor apple generic and certificate leaf[subject.OU] = \"\(team)\""
    }

    /// Whether a running process is that part of the app.
    public static func isMet(by process: pid_t, for identifier: String) -> Bool {
        var code: SecCode?, requirement: SecRequirement?
        guard SecCodeCopyGuestWithAttributes(nil, [kSecGuestAttributePid: process] as CFDictionary, [], &code) == errSecSuccess, let code,
              SecRequirementCreateWithString(text(for: identifier) as CFString, [], &requirement) == errSecSuccess, let requirement
        else { return false }
        return SecCodeCheckValidity(code, [], requirement) == errSecSuccess
    }

    static let teamID: String? = {
        var running: SecCode?, onDisk: SecStaticCode?, information: CFDictionary?
        guard SecCodeCopySelf([], &running) == errSecSuccess, let code = running,
              SecCodeCopyStaticCode(code, [], &onDisk) == errSecSuccess, let bundle = onDisk,
              SecCodeCopySigningInformation(bundle, SecCSFlags(rawValue: kSecCSSigningInformation), &information) == errSecSuccess,
              let team = (information as? [String: Any])?[kSecCodeInfoTeamIdentifier as String] as? String,
              // The value becomes part of a requirement, so nothing but a real team identifier may pass.
              team.count == 10, team.allSatisfy({ $0.isASCII && ($0.isUppercase || $0.isNumber) })
        else { return nil }
        return team
    }()
}
