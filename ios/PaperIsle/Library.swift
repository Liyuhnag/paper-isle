import Foundation
import Observation
import Security

enum LocalStore {
    private static var key: [String: Any] {
        [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: Bundle.main.bundleIdentifier ?? "app.paperisle.reader",
            kSecAttrAccount as String: "paired-mac",
        ]
    }

    static func loadConnection() -> Connection? {
        var query = key
        query[kSecReturnData as String] = true
        var item: CFTypeRef?
        guard SecItemCopyMatching(query as CFDictionary, &item) == errSecSuccess,
              let data = item as? Data else { return nil }
        return try? JSONDecoder().decode(Connection.self, from: data)
    }

    static func save(_ connection: Connection?) throws {
        let status = SecItemDelete(key as CFDictionary)
        guard status == errSecSuccess || status == errSecItemNotFound else { throw ConnectionError.storage }
        guard let connection else { return }
        var record = key
        record[kSecValueData as String] = try JSONEncoder().encode(connection)
        record[kSecAttrAccessible as String] = kSecAttrAccessibleWhenUnlockedThisDeviceOnly
        guard SecItemAdd(record as CFDictionary, nil) == errSecSuccess else { throw ConnectionError.storage }
    }

    private static let file = URL.applicationSupportDirectory.appending(path: "reading-copy.json")

    static func loadBook() -> Book? {
        guard let data = try? Data(contentsOf: file) else { return nil }
        return try? JSONDecoder().decode(Book.self, from: data)
    }

    static func cache(_ book: Book?) throws {
        let manager = FileManager.default
        guard let book else {
            if manager.fileExists(atPath: file.path) { try manager.removeItem(at: file) }
            return
        }
        var url = file
        try manager.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        try JSONEncoder().encode(book).write(to: url, options: [.atomic, .completeFileProtection])
        var properties = URLResourceValues()
        properties.isExcludedFromBackup = true
        try url.setResourceValues(properties)
    }
}

@MainActor @Observable
final class Library {
    private(set) var connection = LocalStore.loadConnection()
    private(set) var book = LocalStore.loadBook()
    private(set) var check: String?
    private(set) var busy = false
    private(set) var online = false
    var message: String?
    private var deadline: Date?

    func pair(_ input: String) async {
        guard !busy, connection == nil else { return }
        guard let invitation = Invitation(input) else {
            message = ConnectionError.invalid.localizedDescription
            return
        }
        busy = true
        message = nil
        defer { busy = false }
        let device = Connection(invitation: invitation)
        do {
            check = try await device.pair(pin: invitation.pin)
            deadline = Date.now.addingTimeInterval(300)
            connection = device
        } catch {
            message = (error as? ConnectionError ?? .offline).localizedDescription
        }
    }

    // The foreground task is cancelled on backgrounding and on a change of device.
    func watch() async {
        guard let device = connection else { return }
        while !Task.isCancelled, device == connection {
            if let deadline, deadline <= .now {
                disconnect()
                message = ConnectionError.expired.localizedDescription
                return
            }
            await refresh()
            try? await Task.sleep(for: .seconds(check == nil ? 8 : 1.5))
        }
    }

    func refresh() async {
        guard let device = connection, !busy else { return }
        busy = true
        defer { busy = false }
        do {
            let update = try await device.refresh(known: book?.id)
            guard device == connection, !Task.isCancelled else { return }
            if case .pending = update {
                message = nil
                return
            }
            if check != nil {
                try LocalStore.save(device)
                check = nil
                deadline = nil
            }
            online = true
            message = nil
            if case let .replace(item) = update, item?.id != book?.id {
                do {
                    try LocalStore.cache(item)
                    book = item
                } catch {
                    message = ConnectionError.storage.localizedDescription
                }
            }
        } catch {
            guard device == connection, !Task.isCancelled else { return }
            online = false
            if case ConnectionError.expired = error {
                disconnect()
                message = ConnectionError.expired.localizedDescription
            } else {
                message = (error as? ConnectionError ?? .offline).localizedDescription
            }
        }
    }

    func disconnect() {
        if let connection { Task { await connection.leave() } }
        connection = nil
        check = nil
        deadline = nil
        online = false
        book = nil
        message = nil
        do {
            try LocalStore.save(nil)
            try LocalStore.cache(nil)
        } catch {
            message = ConnectionError.storage.localizedDescription
        }
    }
}
