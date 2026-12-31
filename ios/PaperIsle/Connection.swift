import Foundation

struct Invitation: Equatable {
    let host: String
    let pin: String

    // QR and keyboard input use the same compact format. Never open a scanned URL.
    init?(_ text: String) {
        let parts = text.trimmingCharacters(in: .whitespacesAndNewlines)
            .lowercased().components(separatedBy: ".")
        guard parts.count == 2, Self.validHost(parts[0]),
              parts[1].wholeMatch(of: /[0-9]{6}/) != nil else { return nil }
        host = parts[0]
        pin = parts[1]
    }

    static func validHost(_ host: String) -> Bool {
        host.wholeMatch(of: /[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?/) != nil
    }
}

struct Book: Codable, Hashable, Identifiable {
    let id: UUID
    let title: String
    let text: String

    var name: String {
        (title as NSString).deletingPathExtension
    }
}

enum ConnectionError: LocalizedError {
    case invalid, expired, offline, storage

    var errorDescription: String? {
        switch self {
        case .invalid: "连接码不正确，请复制 Mac 上的完整连接码。"
        case .expired: "连接码已失效，请在 Mac 上重新生成。"
        case .offline: "暂时连不上 Mac。请检查网络，并确认 Mac 上的纸屿仍在运行。"
        case .storage: "无法在本机保存连接或文稿，请稍后重试。"
        }
    }
}

private final class NoRedirect: NSObject, URLSessionTaskDelegate {
    func urlSession(
        _ session: URLSession, task: URLSessionTask, willPerformHTTPRedirection response: HTTPURLResponse,
        newRequest request: URLRequest, completionHandler: @escaping (URLRequest?) -> Void
    ) {
        completionHandler(nil)
    }
}

struct Connection: Codable, Equatable {
    let host: String
    let token: UUID
    private static let session = URLSession(configuration: .ephemeral, delegate: NoRedirect(), delegateQueue: nil)

    init(invitation: Invitation) {
        host = invitation.host
        token = UUID()
    }

    private func post(_ path: String, fields: [String: String]) async throws -> (Data, Int) {
        guard Invitation.validHost(host), let url = URL(string: "https://\(host).trycloudflare.com/v1/\(path)") else {
            throw ConnectionError.invalid
        }
        var request = URLRequest(url: url, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: 12)
        request.httpMethod = "POST"
        request.setValue("Bearer \(token.uuidString)", forHTTPHeaderField: "Authorization")
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.httpBody = try JSONEncoder().encode(fields)
        let (data, response) = try await Self.session.data(for: request)
        guard let response = response as? HTTPURLResponse, data.count <= 7 * 1024 * 1024 else {
            throw ConnectionError.offline
        }
        switch response.statusCode {
        case 200, 202, 204: return (data, response.statusCode)
        case 401, 410: throw ConnectionError.expired
        case 403 where response.mimeType != "text/html": throw ConnectionError.invalid
        default: throw ConnectionError.offline
        }
    }

    func pair(pin: String) async throws -> String {
        struct Receipt: Decodable { let check: String }
        let (data, _) = try await post("pair", fields: ["pin": pin])
        let receipt = try JSONDecoder().decode(Receipt.self, from: data)
        guard receipt.check.wholeMatch(of: /[0-9]{4}/) != nil else { throw ConnectionError.invalid }
        return receipt.check
    }

    func leave() async {
        // Local removal must also work while the Mac is asleep or has already revoked access.
        _ = try? await post("leave", fields: [:])
    }

    enum Update {
        case pending, unchanged, replace(Book?)
    }

    func refresh(known: UUID?) async throws -> Update {
        struct Shelf: Decodable { let book: Book? }
        let fields = known.map { ["known": $0.uuidString.lowercased()] } ?? [:]
        let (data, status) = try await post("shelf", fields: fields)
        switch status {
        case 202: return .pending
        case 204: return .unchanged
        default: return .replace(try JSONDecoder().decode(Shelf.self, from: data).book)
        }
    }
}
