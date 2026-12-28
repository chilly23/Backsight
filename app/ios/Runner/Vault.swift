import CryptoKit
import Foundation
import Security

/// One encrypted file: "BSV", version byte, then nonce, AES-256-GCM ciphertext and tag.
/// The first four bytes are authenticated as additional data. The key stays in this device's Keychain.
final class Vault {
  enum Failure: LocalizedError {
    case unknownFormat
    case missingKey
    case keychain(OSStatus)

    var errorDescription: String? {
      switch self {
      case .unknownFormat: return "The saved data has an unknown format"
      case .missingKey: return "The key for the saved data is missing"
      case .keychain(let status): return "Keychain error \(status)"
      }
    }
  }

  private static let header = Data([0x42, 0x53, 0x56, 1])
  private static let keyQuery: [String: Any] = [
    kSecClass as String: kSecClassGenericPassword,
    kSecAttrService as String: "app.backsight.mobile.vault",
    kSecAttrAccount as String: "key",
    kSecAttrSynchronizable as String: false,
  ]

  /// Nil only when nothing was ever saved.
  func load() throws -> Data? {
    let file = try location()
    guard FileManager.default.fileExists(atPath: file.path) else { return nil }
    let data = try Data(contentsOf: file)
    guard data.starts(with: Self.header) else { throw Failure.unknownFormat }
    guard let key = try findKey() else { throw Failure.missingKey }
    let box = try AES.GCM.SealedBox(combined: Data(data.dropFirst(Self.header.count)))
    return try AES.GCM.open(box, using: key, authenticating: Self.header)
  }

  func save(_ bytes: Data) throws {
    let file = try location()
    let key: SymmetricKey
    if let existing = try findKey() {
      key = existing
    } else {
      // A new key would make a file that is already there unreadable without a word.
      guard !FileManager.default.fileExists(atPath: file.path) else { throw Failure.missingKey }
      key = try createKey()
    }
    guard let sealed = try AES.GCM.seal(bytes, using: key, authenticating: Self.header).combined else {
      throw Failure.unknownFormat
    }
    try (Self.header + sealed).write(
      to: file, options: [.atomic, .completeFileProtectionUntilFirstUserAuthentication])
  }

  /// The key goes first: without it, whatever is left on the flash storage is noise.
  func wipe() throws {
    let status = SecItemDelete(Self.keyQuery as CFDictionary)
    guard status == errSecSuccess || status == errSecItemNotFound else { throw Failure.keychain(status) }
    let file = try location()
    if FileManager.default.fileExists(atPath: file.path) { try FileManager.default.removeItem(at: file) }
  }

  /// The folder carries the backup exclusion, because each atomic write replaces the file itself.
  private func location() throws -> URL {
    let support = try FileManager.default.url(
      for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: true)
    var folder = support.appendingPathComponent("Vault", isDirectory: true)
    try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    var values = URLResourceValues()
    values.isExcludedFromBackup = true
    try folder.setResourceValues(values)
    return folder.appendingPathComponent("vault.bin")
  }

  private func findKey() throws -> SymmetricKey? {
    var query = Self.keyQuery
    query[kSecReturnData as String] = true
    query[kSecMatchLimit as String] = kSecMatchLimitOne
    var item: CFTypeRef?
    let status = SecItemCopyMatching(query as CFDictionary, &item)
    if status == errSecItemNotFound { return nil }
    guard status == errSecSuccess, let data = item as? Data else { throw Failure.keychain(status) }
    return SymmetricKey(data: data)
  }

  private func createKey() throws -> SymmetricKey {
    let key = SymmetricKey(size: .bits256)
    var item = Self.keyQuery
    item[kSecValueData as String] = key.withUnsafeBytes { Data($0) }
    item[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
    let status = SecItemAdd(item as CFDictionary, nil)
    guard status == errSecSuccess else { throw Failure.keychain(status) }
    return key
  }
}
