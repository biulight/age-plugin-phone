import XCTest
@testable import PhoneIdentityCore

final class NativeConfirmationTests: XCTestCase {
    func testBackgroundDismissalCancelsOnceAndLateButtonCannotConfirmRetry() throws {
        var state = NativeConfirmation()
        var outcomes: [Bool] = []
        let old = try XCTUnwrap(state.begin { outcomes.append($0) })
        XCTAssertNil(state.begin { _ in XCTFail("replaced pending alert") })
        let cancel = try XCTUnwrap(state.cancel())
        XCTAssertNil(state.cancel())
        XCTAssertFalse(state.owns(old))
        cancel()
        XCTAssertEqual(outcomes, [false])

        let retry = try XCTUnwrap(state.begin { outcomes.append($0) })
        XCTAssertNil(state.take(old))
        XCTAssertTrue(state.owns(retry))
        state.take(retry)?(true)
        XCTAssertNil(state.take(retry))
        XCTAssertNil(state.cancel())
        XCTAssertEqual(outcomes, [false, true])
    }
}
