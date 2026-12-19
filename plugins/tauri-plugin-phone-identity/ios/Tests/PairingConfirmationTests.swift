import PhoneIdentityCore
import UIKit
import XCTest
@testable import tauri_plugin_phone_identity

@MainActor
final class PairingConfirmationTests: XCTestCase {
    private enum Exit { case interruptDuringPresentation, fullScreenCover, cancel }

    func testInterruptionDuringPresentation() async throws {
        try await checkDismissal(.interruptDuringPresentation)
    }

    func testReturningFromFullScreenCover() async throws {
        try await checkDismissal(.fullScreenCover)
    }

    func testCancelAndRetry() async throws {
        try await checkDismissal(.cancel)
    }

    private func checkDismissal(_ exit: Exit) async throws {
        let scene = try XCTUnwrap(UIApplication.shared.connectedScenes.first as? UIWindowScene)
        let window = UIWindow(windowScene: scene)
        let root = UIViewController()
        window.rootViewController = root
        window.makeKeyAndVisible()
        defer { window.isHidden = true }
        for frames: [String]? in [nil, ["test"]] {
            guard root.presentedViewController == nil else { return XCTFail("Previous page blocked retry") }
            var results = [PairingPresentation.Result]()
            let page = try XCTUnwrap(PairingConfirmationViewController(
                dark: false, label: "Test", fingerprint: String(repeating: "0", count: 64), frames: frames
            ) { results.append($0) })
            if exit == .interruptDuringPresentation {
                root.present(page, animated: true)
                XCTAssertTrue(root.presentedViewController === page)
                XCTAssertTrue(page.isBeingPresented)
                page.interrupt()
            } else {
                let presented = expectation(description: "present page")
                root.present(page, animated: false) { presented.fulfill() }
                await fulfillment(of: [presented], timeout: 3)
                XCTAssertNotNil(page.view.window)
            }
            if exit == .fullScreenCover {
                let overlay = UIViewController()
                overlay.modalPresentationStyle = .fullScreen
                let covered = expectation(description: "cover page")
                page.present(overlay, animated: false) { covered.fulfill() }
                await fulfillment(of: [covered], timeout: 3)
                XCTAssertEqual(results, [.interrupted])
                XCTAssertTrue(page.presentedViewController === overlay)
                overlay.dismiss(animated: false)
            } else if exit == .cancel {
                let content = try XCTUnwrap(page.view as? PairingViews)
                (frames == nil ? content.cancel : content.back).sendActions(for: .touchUpInside)
            }
            for _ in 0..<100 where root.presentedViewController != nil {
                try await Task.sleep(for: .milliseconds(15))
            }
            page.interrupt()
            XCTAssertEqual(results, [exit == .cancel ? .cancelled : .interrupted])
            XCTAssertNil(root.presentedViewController)
            XCTAssertNil(page.viewIfLoaded?.window)
        }
    }
}
