import XCTest
@testable import PaperIsle

final class ConnectionTests: XCTestCase {
    func testCodeContainsOnlyASingleTunnelLabelAndSixDigits() throws {
        let input = try XCTUnwrap(Invitation("  Moon-2-Sea.009812\n"))
        XCTAssertEqual(input.host, "moon-2-sea")
        XCTAssertEqual(input.pin, "009812")
        XCTAssertEqual(input, Invitation("moon-2-sea.009812"))
        for value in [
            "", "123456", "example.com.123456", "a.12345", "a.1234567", "a.１２３４５６",
            "a-.123456", "-a.123456", "https://example.123456", "a@b.123456",
            "a:8080.123456", "a/b.123456", String(repeating: "a", count: 64) + ".123456",
        ] {
            XCTAssertNil(Invitation(value), value)
        }
    }

    func testEachAttemptHasSeparateCredentials() throws {
        let invitation = try XCTUnwrap(Invitation("sample-name.123456"))
        let connection = Connection(invitation: invitation)
        XCTAssertNotEqual(connection.token, Connection(invitation: invitation).token)
        XCTAssertEqual(connection, try JSONDecoder().decode(Connection.self, from: JSONEncoder().encode(connection)))
    }

    func testBookCanBeReadOffline() throws {
        let body = Data(##"{"id":"d372f700-94eb-4ae1-9eca-51ba1b8794ee","title":"湖畔.md","text":"# 湖畔\n\n水面很静。"}"##.utf8)
        let book = try JSONDecoder().decode(Book.self, from: body)
        XCTAssertEqual(book.name, "湖畔")
        XCTAssertEqual(try JSONDecoder().decode(Book.self, from: JSONEncoder().encode(book)), book)
    }
}
