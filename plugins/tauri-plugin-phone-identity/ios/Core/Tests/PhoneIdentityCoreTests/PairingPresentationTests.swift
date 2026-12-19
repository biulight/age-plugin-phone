import XCTest
@testable import PhoneIdentityCore

final class PairingPresentationTests: XCTestCase {
    let fingerprint = String(repeating: "0123456789abcdef", count: 4)

    func testOnlyExactGroupedTextCanConfirmOnce() throws {
        var session = try XCTUnwrap(PairingPresentation(fingerprint: fingerprint, now: 10))
        let grouped = Array(repeating: "0123 4567 89ab cdef", count: 4).joined(separator: "\n")
        XCTAssertEqual(session.grouped, grouped)
        for i in grouped.indices {
            var other = session
            var wrong = grouped
            wrong.replaceSubrange(i...i, with: grouped[i] == "0" ? "1" : "0")
            XCTAssertEqual(other.finish(.confirmed, displayed: wrong, now: 11), .mismatch)
            XCTAssertNil(other.finish(.confirmed, displayed: grouped, now: 12))
        }
        XCTAssertEqual(session.finish(.confirmed, displayed: grouped, now: 309.9), .confirmed)
        XCTAssertNil(session.finish(.confirmed, displayed: grouped, now: 309.9))
        for malformed in [fingerprint.uppercased(), String(fingerprint.dropLast()), fingerprint + " ", String(repeating: "z", count: 64)] {
            XCTAssertNil(PairingPresentation(fingerprint: malformed))
        }
    }

    func testDeadlineAndCancellationCloseTheExactSession() throws {
        let session = try XCTUnwrap(PairingPresentation(fingerprint: fingerprint, now: 42))
        XCTAssertEqual(session.remaining(now: 42), 300)
        XCTAssertEqual(session.remaining(now: 341.9), 1)
        for time in [41.0, 342, 343] {
            var attempt = session
            XCTAssertEqual(attempt.finish(.confirmed, displayed: session.grouped, now: time), .expired)
            XCTAssertNil(attempt.finish(.confirmed, displayed: session.grouped, now: 43))
        }
        for reason in [PairingPresentation.Result.cancelled, .interrupted, .qrFailure, .expired] {
            var attempt = session
            XCTAssertEqual(attempt.finish(reason), reason)
            XCTAssertNil(attempt.finish(.confirmed, displayed: session.grouped, now: 44))
        }
    }
}
