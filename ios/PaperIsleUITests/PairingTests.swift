import XCTest

@MainActor
final class PairingTests: XCTestCase {
    func testBadCode() throws {
        let app = XCUIApplication()
        app.launch()
        let field = app.textFields["code"]
        try XCTSkipUnless(field.waitForExistence(timeout: 6), "A device is already paired")
        field.tap()
        field.typeText("123456")
        app.buttons["用连接码配对"].tap()
        XCTAssertTrue(app.staticTexts["message"].waitForExistence(timeout: 3))
        XCTAssertTrue(app.buttons["扫码连接"].exists)
    }

    // The opt-in Rust integration test supplies an ephemeral code for a test-only Mac session.
    func testCloudflarePairing() throws {
        let code = ProcessInfo.processInfo.environment["PAPER_ISLE_CODE"]
        guard let code else { throw XCTSkip("Start with the Mac integration test") }
        let app = XCUIApplication()
        app.launch()
        let field = app.textFields["code"]
        XCTAssertTrue(field.waitForExistence(timeout: 12))
        field.tap()
        field.typeText(code)
        app.buttons["用连接码配对"].tap()
        XCTAssertTrue(app.staticTexts["check"].waitForExistence(timeout: 25))
        let book = app.buttons["book"]
        XCTAssertTrue(book.waitForExistence(timeout: 40))
        book.tap()
        XCTAssertTrue(app.staticTexts["湖面很静。"].waitForExistence(timeout: 8))
        app.terminate()
        app.launch()
        XCTAssertTrue(book.waitForExistence(timeout: 12))
        app.buttons["connection"].tap()
        app.buttons["断开连接"].tap()
        app.buttons["断开并移除副本"].tap()
        XCTAssertTrue(field.waitForExistence(timeout: 10))
    }
}
