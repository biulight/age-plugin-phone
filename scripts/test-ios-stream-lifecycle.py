#!/usr/bin/env python3
"""Exercise iOS stream closure, request outcomes and retries with delayed callbacks."""
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "plugins/tauri-plugin-phone-identity/ios/Sources/StreamTransport.swift"
HARNESS = r'''
import Foundation

enum TestError: Error { case disconnected }
final class NWConnection {
    enum State { case ready, failed(Error), cancelled, waiting }
    struct ContentContext { static let finalMessage = ContentContext() }
    enum SendCompletion { case contentProcessed((Error?) -> Void) }
    var stateUpdateHandler: ((State) -> Void)?
    var bytes = Data()
    var sends = 0
    var cancels = 0
    var stateOnStart: State = .ready
    var pendingReceive: ((Data?, ContentContext?, Bool, Error?) -> Void)?
    var pendingSend: ((Error?) -> Void)?
    var holdSend = false
    var completeWithLastBytes = false
    func start(queue: DispatchQueue) { stateUpdateHandler?(stateOnStart) }
    func receive(minimumIncompleteLength: Int, maximumLength: Int,
                 completion: @escaping (Data?, ContentContext?, Bool, Error?) -> Void) {
        guard !bytes.isEmpty else {
            pendingReceive = completion
            return
        }
        let data = Data(bytes.prefix(maximumLength)); bytes.removeFirst(data.count)
        completion(data, nil, completeWithLastBytes && bytes.isEmpty, nil)
    }
    func send(content: Data, contentContext: ContentContext, isComplete: Bool,
              completion: SendCompletion) {
        sends += 1
        if case .contentProcessed(let callback) = completion {
            if holdSend { pendingSend = callback } else { callback(nil) }
        }
    }
    func cancel() { cancels += 1; stateUpdateHandler?(.cancelled) }
    func peerCloses() {
        let callback = pendingReceive
        pendingReceive = nil
        callback?(nil, nil, true, nil)
    }
}

@main struct Harness {
    // A send can report success after a connection has already been lost.
    // Exercise both sides of the retry: the old callback cannot finish the
    // next verification, and the next request can still send its own response.
    static func retryAfter(_ failure: String, expected: String, sending: Bool) throws {
        var owner = AutomaticWifiOwner()
        var feedback = RequestFeedback()
        let wifi = WifiAutoListenStatusReport(enabled: true, state: "listening", networkReady: true, errorCategory: nil)
        func finish(_ token: UUID, _ error: String?) {
            if owner.release(matching: token) { feedback.finish(transport: .wifi, error: error) }
        }
        func start(_ connection: NWConnection, _ id: UInt8) throws -> (UUID, PhoneStreamSession) {
            let token = owner.reserve()!
            precondition(!owner.ready(.stream, owner: token))
            precondition(owner.ready(.discovery, owner: token))
            precondition(owner.accept(owner: token))
            connection.bytes = try StreamTransportCodec.encode(
                purpose: .unwrap, direction: 1, sessionId: Data(repeating: id, count: 16), body: Data([id]))
            let session = PhoneStreamSession(connection: connection, purpose: .unwrap)
            session.watchPeerDisconnect { finish(token, "wifi_transport_failure") }
            session.start { result in
                precondition((try? result.get()) == Data([id]))
                feedback.begin(transport: .wifi, label: "fixture", fingerprint: String(repeating: String(id), count: 64), deadline: 120)
            }
            return (token, session)
        }
        let first = NWConnection()
        let (old, session) = try start(first, 1)
        if sending {
            first.holdSend = true
            feedback.sending(deadline: 130)
            session.sendResponse(Data([3])) { _ in finish(old, nil) }
            precondition(first.pendingSend != nil)
        }
        if failure == "wifi_transport_failure" { first.peerCloses() }
        else { finish(old, failure); session.close() }
        let stopped = feedback.snapshot(wifi: wifi)
        precondition(stopped.currentRequest == nil && stopped.lastRequest?.outcome == expected)

        let second = NWConnection()
        let (fresh, retry) = try start(second, 2)
        first.pendingSend?(nil)
        first.peerCloses()
        finish(old, "timeout")
        let active = feedback.snapshot(wifi: wifi)
        precondition(owner.token == fresh && active.currentRequest?.phase == "verifying")
        precondition(active.lastRequest?.outcome == expected)
        precondition(first.sends == (sending ? 1 : 0))
        feedback.sending(deadline: 140)
        retry.sendResponse(Data([4])) { result in
            guard case .success = result else { preconditionFailure("retry failed") }
            finish(fresh, nil)
        }
        precondition(second.sends == 1 && owner.token == nil)
        precondition(feedback.snapshot(wifi: wifi).lastRequest?.outcome == "response_sent")
    }

    static func main() throws {
        precondition(pairingTransportFailure(StreamTransportError.timeout) == "pairing_timeout")
        precondition(pairingTransportFailure(StreamTransportError.malformed) == "malformed_message")
        for error: Error in [StreamTransportError.disconnected, StreamTransportError.unavailable, TestError.disconnected] {
            precondition(pairingTransportFailure(error) == "wifi_transport_failure")
        }

        func status(_ state: String, _ recipient: String?) -> IdentityStatusReport {
            let peer = PairedDesktopSummary(handle: "test", displayLabel: "untrusted",
                                            transcriptFingerprint: "test", deletionPending: false)
            return IdentityStatusReport(state: state, publicRecipient: recipient,
                pairedDesktops: [peer, peer], recoveryRequired: true, errorCategory: nil)
        }
        for language in [PresentationLanguage.english, .simplifiedChinese] {
            let prompt = language.deletionPrompt(status("ready", "public-example"))!
            precondition(prompt.message.contains("public-example") && !prompt.message.contains("untrusted"))
            precondition(prompt.message.contains(language.text("Pairings affected: 2", "受影响的配对数：2")))
            precondition(prompt.message.contains(language.text("Encrypted files remain", "密文仍会保留")))
            precondition(prompt.action.contains(language.text("I verified recovery", "已验证恢复")))
            precondition(language.deletionPrompt(status("ready", nil)) == nil)
            precondition(language.deletionPrompt(status("unavailable", "public-example")) == nil)
            let pending = language.deletionPrompt(status("deletion_pending", nil))!
            precondition(pending.action == language.text("Finish cleanup", "完成清理"))
            precondition(!pending.message.contains(language.text("Pairings affected", "受影响的配对数")))
        }
        for (failure, expected) in [("user_cancelled", "cancelled"), ("timeout", "timed_out"),
                                    ("wifi_transport_failure", "connection_lost"), ("lifecycle_cancelled", "interrupted")] {
            try retryAfter(failure, expected: expected, sending: false)
            try retryAfter(failure, expected: failure == "timeout" ? "send_timed_out" : expected, sending: true)
        }
        var owner = AutomaticWifiOwner()
        let old = owner.reserve()!
        precondition(owner.reserve() == nil)
        precondition(!owner.ready(.stream, owner: old))
        precondition(!owner.ready(.stream, owner: old))
        precondition(owner.ready(.discovery, owner: old))
        precondition(owner.accept(owner: old))
        precondition(!owner.ready(.stream, owner: old))
        precondition(!owner.release(matching: old, listenerOnly: true))
        precondition(!owner.accept(owner: old))
        // A local pairing takes over while the old request's callback is queued.
        precondition(owner.release(matching: nil))
        precondition(!owner.release(matching: old))
        let retry = owner.reserve()!
        precondition(!owner.ready(.discovery, owner: retry))
        precondition(!owner.ready(.stream, owner: old))
        precondition(!owner.accept(owner: old))
        precondition(owner.ready(.stream, owner: retry))
        precondition(!owner.release(matching: old))
        precondition(owner.token == retry)
        precondition(owner.release(matching: retry))
        precondition(!owner.release(matching: retry))

        let wifi = WifiAutoListenStatusReport(enabled: true, state: "listening", networkReady: true, errorCategory: nil)
        var feedback = RequestFeedback()
        feedback.finish(transport: .wifi, error: "wifi_transport_failure")
        precondition(feedback.snapshot(wifi: wifi).lastRequest == nil)
        let fingerprint = String(repeating: "a", count: 64)
        for (error, outcome) in [("user_cancelled", "cancelled"), ("timeout", "timed_out"),
                                 ("wifi_transport_failure", "connection_lost"),
                                 ("lifecycle_cancelled", "interrupted"), ("authentication_failed", "failed")] {
            feedback.begin(transport: .wifi, label: "  PC\n\u{202e}test", fingerprint: fingerprint, deadline: 120)
            let active = feedback.snapshot(wifi: wifi)
            precondition(active.currentRequest?.phase == "verifying")
            precondition(active.currentRequest?.deadlineUnixMs == 120000)
            precondition(active.currentRequest?.desktopLabel == "PC  test")
            feedback.finish(transport: .wifi, error: error, now: 100)
            feedback.finish(transport: .wifi, error: nil, now: 101)
            let stopped = feedback.snapshot(wifi: wifi)
            precondition(stopped.revision > active.revision && stopped.currentRequest == nil)
            precondition(stopped.lastRequest?.outcome == outcome && stopped.lastRequest?.finishedAtUnix == 100)
        }
        feedback.begin(transport: .wifi, label: "test", fingerprint: fingerprint, deadline: 110)
        feedback.sending(deadline: 118)
        let sending = feedback.snapshot(wifi: wifi)
        precondition(sending.currentRequest?.phase == "sending_response")
        precondition(sending.currentRequest?.deadlineUnixMs == 118000)
        feedback.finish(transport: .wifi, error: nil, now: 109)
        let sent = feedback.snapshot(wifi: wifi)
        precondition(sent.lastRequest?.outcome == "response_sent")
        let encoded = try JSONEncoder().encode(sent)
        precondition(!String(decoding: encoded, as: UTF8.self).contains(fingerprint))
        let deadline = QRResponseDeadline(end: 11, now: 10.125, uptime: 5)
        precondition(deadline.remaining(now: 10.125, uptime: 5) == 0.875)
        precondition(deadline.remaining(now: 11, uptime: 5.1) == 0)
        precondition(deadline.remaining(now: 9, uptime: 5.875) == 0)
        precondition(QRResponseDeadline(end: 11, now: 12, uptime: 5).remaining(now: 12, uptime: 5) == 0)
        // A scanner failure before consumption must not replace an earlier outcome.
        feedback.finish(transport: .qr, error: "malformed_message")
        precondition(feedback.snapshot(wifi: wifi).lastRequest?.outcome == "response_sent")
        feedback.begin(transport: .qr, label: "scanner", fingerprint: fingerprint, deadline: 120)
        feedback.finish(transport: .wifi, error: "user_cancelled")
        feedback.sending(deadline: 111)
        precondition(feedback.snapshot(wifi: wifi).currentRequest?.phase == "verifying")
        precondition(!feedback.displaying(fingerprint: "stale", deadline: 140))
        precondition(feedback.displaying(fingerprint: fingerprint, deadline: 140))
        let displaying = feedback.snapshot(wifi: wifi)
        precondition(displaying.currentRequest?.transport == .qr)
        precondition(displaying.currentRequest?.phase == "displaying_response")
        precondition(displaying.currentRequest?.deadlineUnixMs == 140000)
        feedback.interrupt()
        feedback.finish(transport: .qr, error: nil)
        precondition(!feedback.displaying(fingerprint: fingerprint, deadline: 140))
        precondition(feedback.snapshot(wifi: wifi).lastRequest?.outcome == "interrupted")
        feedback.begin(transport: .qr, label: "expires", fingerprint: fingerprint, deadline: 150)
        precondition(feedback.activeQRFingerprint == fingerprint)
        precondition(feedback.displaying(fingerprint: fingerprint, deadline: 151))
        feedback.finish(transport: .qr, error: "expired", now: 151)
        feedback.finish(transport: .qr, error: nil)
        precondition(feedback.activeQRFingerprint == nil)
        precondition(feedback.snapshot(wifi: wifi).lastRequest?.outcome == "request_expired")
        feedback.begin(transport: .qr, label: "retry", fingerprint: fingerprint, deadline: 160)
        precondition(feedback.displaying(fingerprint: fingerprint, deadline: 180))
        feedback.finish(transport: .qr, error: nil)
        let shown = feedback.snapshot(wifi: wifi)
        precondition(shown.currentRequest == nil && shown.lastRequest?.transport == .qr)
        precondition(shown.lastRequest?.outcome == "response_displayed")
        let snapshot = String(decoding: try JSONEncoder().encode(shown), as: UTF8.self)
        precondition(!snapshot.contains(fingerprint) && !snapshot.contains("retry"))
        feedback.clear()
        precondition(feedback.snapshot(wifi: wifi).lastRequest == nil)

        let connection = NWConnection()
        connection.bytes = try StreamTransportCodec.encode(
            purpose: .unwrap, direction: 1,
            sessionId: Data(repeating: 1, count: 16), body: Data([42]))
        let session = PhoneStreamSession(connection: connection, purpose: .unwrap)
        var requestCallbacks = 0
        var disconnectCallbacks = 0
        session.watchPeerDisconnect { disconnectCallbacks += 1 }
        session.start { _ in requestCallbacks += 1 }
        connection.peerCloses()
        var lateSendFailed = false
        session.sendResponse(Data([43])) { result in
            if case .failure = result { lateSendFailed = true }
        }
        precondition(requestCallbacks == 1)
        precondition(disconnectCallbacks == 1)
        precondition(lateSendFailed)
        precondition(connection.sends == 0)

        let lateWatch = NWConnection()
        lateWatch.bytes = try StreamTransportCodec.encode(
            purpose: .unwrap, direction: 1,
            sessionId: Data(repeating: 3, count: 16), body: Data([45]))
        let lateWatchSession = PhoneStreamSession(connection: lateWatch, purpose: .unwrap)
        var lateWatchCallbacks = 0
        lateWatchSession.start { _ in }
        lateWatch.peerCloses()
        lateWatchSession.watchPeerDisconnect { lateWatchCallbacks += 1 }
        precondition(lateWatchCallbacks == 1)

        let coalescedClose = NWConnection()
        coalescedClose.bytes = try StreamTransportCodec.encode(
            purpose: .unwrap, direction: 1,
            sessionId: Data(repeating: 4, count: 16), body: Data([46]))
        coalescedClose.completeWithLastBytes = true
        let coalescedSession = PhoneStreamSession(connection: coalescedClose, purpose: .unwrap)
        var coalescedRequestCallbacks = 0
        var coalescedDisconnectCallbacks = 0
        coalescedSession.watchPeerDisconnect { coalescedDisconnectCallbacks += 1 }
        coalescedSession.start { _ in coalescedRequestCallbacks += 1 }
        precondition(coalescedRequestCallbacks == 1)
        precondition(coalescedDisconnectCallbacks == 1)

        let initialFailure = NWConnection()
        initialFailure.stateOnStart = .failed(TestError.disconnected)
        let failedSession = PhoneStreamSession(connection: initialFailure, purpose: .unwrap)
        var initialFailureCallbacks = 0
        var initialDisconnectCallbacks = 0
        failedSession.watchPeerDisconnect { initialDisconnectCallbacks += 1 }
        failedSession.start { result in
            if case .failure = result { initialFailureCallbacks += 1 }
        }
        precondition(initialFailureCallbacks == 1)
        precondition(initialDisconnectCallbacks == 0)

        let localClose = NWConnection()
        localClose.bytes = try StreamTransportCodec.encode(
            purpose: .unwrap, direction: 1,
            sessionId: Data(repeating: 2, count: 16), body: Data([44]))
        let localSession = PhoneStreamSession(connection: localClose, purpose: .unwrap)
        var localDisconnectCallbacks = 0
        localSession.start { _ in }
        localSession.watchPeerDisconnect { localDisconnectCallbacks += 1 }
        localSession.close()
        precondition(localDisconnectCallbacks == 0)
    }
}
'''

with tempfile.TemporaryDirectory(prefix="phone-ios-stream-test-") as temporary:
    work = Path(temporary)
    session_source = work / "StreamSession.swift"
    session_source.write_text(
        SOURCE.read_text().split("final class ForegroundStreamListener")[0]
        .replace("import Network\n", "")
    )
    harness = work / "Harness.swift"
    harness.write_text(HARNESS)
    executable = work / "stream-lifecycle"
    subprocess.run([
        "swiftc", "-module-cache-path", str(work / "module-cache"),
        str(session_source), str(SOURCE.with_name("Reports.swift")), str(SOURCE.with_name("PresentationLanguage.swift")),
        str(harness), "-o", str(executable)
    ], check=True)
    subprocess.run([str(executable)], check=True)
