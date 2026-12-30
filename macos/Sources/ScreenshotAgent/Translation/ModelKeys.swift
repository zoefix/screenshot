import Foundation
import ScreenshotKit
import Security

/// Looks after the keys of models. A key belongs to the address that it was given for: whoever changes the address in the
/// preferences does not get it sent there.
nonisolated protocol KeyKeeping: Sendable {
    func key(for access: ModelAccess) -> String?
    /// Does not touch the key itself, so the system never has a reason to ask the user.
    func hasKey(for access: ModelAccess) -> Bool
    /// Returns whether it has worked.
    func keep(_ key: String, for access: ModelAccess) -> Bool
    func forget(_ access: ModelAccess) -> Bool
}

/// The keychain of the user. It lets only this very program read what it has kept.
nonisolated struct ModelKeys: KeyKeeping {
    private static let service = AppIdentity.bundleID + ".models"

    func key(for access: ModelAccess) -> String? {
        guard var query = item(for: access) else { return nil }
        query[kSecReturnData] = true
        var result: CFTypeRef?
        let status = SecItemCopyMatching(query as CFDictionary, &result)
        guard status == errSecSuccess, let data = result as? Data else {
            if status != errSecItemNotFound { Log.app.error("The keychain does not give a key: \(status)") }
            return nil
        }
        return String(data: data, encoding: .utf8)
    }

    func hasKey(for access: ModelAccess) -> Bool {
        guard var query = item(for: access) else { return false }
        query[kSecReturnAttributes] = true
        return SecItemCopyMatching(query as CFDictionary, nil) == errSecSuccess
    }

    func keep(_ key: String, for access: ModelAccess) -> Bool {
        guard let query = item(for: access), !key.isEmpty else { return false }
        let data = Data(key.utf8), status = SecItemUpdate(query as CFDictionary, [kSecValueData: data] as CFDictionary)
        if status == errSecSuccess { return true }
        // One that another copy of the app has kept cannot be changed, but it can be replaced.
        if status != errSecItemNotFound { SecItemDelete(query as CFDictionary) }
        var new = query
        new[kSecValueData] = data
        new[kSecAttrLabel] = "\(AppIdentity.name) – \(access.service.name ?? access.place ?? "")"
        new[kSecAttrDescription] = "API key"
        let result = SecItemAdd(new as CFDictionary, nil)
        if result != errSecSuccess { Log.app.error("The keychain does not keep a key: \(result)") }
        return result == errSecSuccess
    }

    func forget(_ access: ModelAccess) -> Bool {
        guard let query = item(for: access) else { return false }
        let status = SecItemDelete(query as CFDictionary)
        return status == errSecSuccess || status == errSecItemNotFound
    }

    private func item(for access: ModelAccess) -> [CFString: Any]? {
        guard let place = access.place else { return nil }
        return [kSecClass: kSecClassGenericPassword, kSecAttrService: Self.service, kSecAttrAccount: place]
    }
}
