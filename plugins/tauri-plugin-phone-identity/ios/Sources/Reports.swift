import Foundation

struct PairedDesktopSummary: Codable {
    let handle: String
    let displayLabel: String
    let transcriptFingerprint: String
    let deletionPending: Bool
}

struct IdentityStatusReport: Codable {
    let state: String
    let publicRecipient: String?
    let pairedDesktops: [PairedDesktopSummary]
    let recoveryRequired: Bool
    let errorCategory: String?
}

struct LifecycleReport: Codable {
    let completed: Bool
    let state: String
    let errorCategory: String?
}

struct PhonePairingReport: Codable {
    let paired: Bool
    let desktopLabel: String?
    let transcriptFingerprint: String?
    let errorCategory: String?
}

struct PhoneUnwrapReport: Codable {
    let authenticated: Bool
    let responseDisplayed: Bool
    let requestFingerprint: String?
    let errorCategory: String?
}

struct PairingOfferScanReport: Codable {
    let scannerStarted: Bool
    let messageVerified: Bool
    let desktopLabel: String?
    let offerFingerprint: String?
    let framesAccepted: UInt32
    let errorCategory: String?
}

struct WifiAutoListenStatusReport: Codable {
    let enabled: Bool
    let state: String
    let networkReady: Bool
    let errorCategory: String?
}

struct PhoneRuntimeStatus: Encodable {
    enum Transport: String, Encodable { case wifi, qr }
    struct Current: Encodable {
        let transport: Transport
        let desktopLabel: String
        let requestFingerprint: String
        var phase: String
        var deadlineUnixMs: UInt64
    }
    struct Last: Encodable {
        let transport: Transport
        let outcome: String
        let finishedAtUnix: UInt64
    }
    let revision: UInt64
    let wifi: WifiAutoListenStatusReport
    let currentRequest: Current?
    let lastRequest: Last?
}

// Presentation only. Keep signed labels intact in the transcript and paired state.
func displayHint(_ label: String) -> String {
    label.unicodeScalars.map { scalar -> String in
        switch scalar.properties.generalCategory {
        case .control, .format, .lineSeparator, .paragraphSeparator: return " "
        default: return String(scalar)
        }
    }.joined().trimmingCharacters(in: .whitespacesAndNewlines)
}

// Bound native QR display by the signed expiry even if the wall clock moves.
struct QRResponseDeadline {
    let end: TimeInterval
    private let uptimeEnd: TimeInterval

    init(end: TimeInterval, now: TimeInterval = Date().timeIntervalSince1970,
         uptime: TimeInterval = ProcessInfo.processInfo.systemUptime) {
        self.end = end
        uptimeEnd = uptime + min(300, max(0, end - now))
    }

    func remaining(now: TimeInterval = Date().timeIntervalSince1970,
                   uptime: TimeInterval = ProcessInfo.processInfo.systemUptime) -> TimeInterval {
        max(0, min(end - now, uptimeEnd - uptime))
    }
}

// Confined to the plugin state queue. Only durably consumed requests reach
// begin(). A socket failure before verification must not replace the last result.
struct RequestFeedback {
    private var revision: UInt64 = 0
    private var current: PhoneRuntimeStatus.Current?
    private var last: PhoneRuntimeStatus.Last?

    mutating func begin(transport: PhoneRuntimeStatus.Transport, label: String, fingerprint: String, deadline: TimeInterval) {
        current = .init(transport: transport, desktopLabel: displayHint(label), requestFingerprint: fingerprint,
                        phase: "verifying", deadlineUnixMs: UInt64(deadline * 1000))
    }

    mutating func sending(deadline: TimeInterval) {
        guard current?.transport == .wifi else { return }
        current?.phase = "sending_response"
        current?.deadlineUnixMs = UInt64(deadline * 1000)
    }

    mutating func displaying(fingerprint: String, deadline: TimeInterval) -> Bool {
        guard current?.transport == .qr, current?.phase == "verifying",
              current?.requestFingerprint == fingerprint else { return false }
        current?.phase = "displaying_response"
        current?.deadlineUnixMs = UInt64(deadline * 1000)
        return true
    }

    var activeQRFingerprint: String? {
        current?.transport == .qr ? current?.requestFingerprint : nil
    }

    mutating func interrupt() {
        if let transport = current?.transport { finish(transport: transport, error: "lifecycle_cancelled") }
    }

    mutating func finish(transport: PhoneRuntimeStatus.Transport, error: String?, now: TimeInterval = Date().timeIntervalSince1970) {
        guard let request = current, request.transport == transport else { return }
        current = nil
        let outcome: String
        switch error {
        case nil where request.phase == "sending_response": outcome = "response_sent"
        case nil where request.phase == "displaying_response": outcome = "response_displayed"
        case "user_cancelled": outcome = "cancelled"
        case "expired": outcome = "request_expired"
        case "timeout" where request.phase == "sending_response": outcome = "send_timed_out"
        case "timeout": outcome = "timed_out"
        case "wifi_transport_failure": outcome = "connection_lost"
        case "lifecycle_cancelled": outcome = "interrupted"
        default: outcome = "failed"
        }
        last = .init(transport: transport, outcome: outcome, finishedAtUnix: UInt64(max(0, now)))
    }

    mutating func clear() {
        current = nil
        last = nil
    }

    mutating func snapshot(wifi: WifiAutoListenStatusReport) -> PhoneRuntimeStatus {
        revision += 1
        return PhoneRuntimeStatus(revision: revision, wifi: wifi, currentRequest: current, lastRequest: last)
    }
}

struct CapabilityReport: Codable {
    let platform: String
    let osVersion: String
    let hardwareKeyAvailable: Bool
    let strongUserVerification: String
    let secureLockScreen: Bool
    let authBoundKeyAgreement: Bool
    let leftoverProbeKey: Bool
    let errorCategory: String?
}

struct IdentityCustodyReport: Codable {
    let noBackupStorage: Bool
    let identityHardwareBacked: Bool
    let identityAgreeOnly: Bool
    let identityAuthPerUse: Bool
    let identityStrongUserVerification: Bool
    let signingHardwareBacked: Bool
    let signingSignOnly: Bool
    let signingNoUserAuth: Bool
    let privateKeysNonExportable: Bool
    let keysDistinct: Bool
    let metadataBound: Bool
    let reopened: Bool
    let duplicateRejected: Bool
    let preparingRecovered: Bool
    let cleanupComplete: Bool
    let errorCategory: String?
}

struct ProbeKeyReport: Codable {
    let generated: Bool
    let securityLevel: String
    let originGenerated: Bool
    let purposeAgreeKey: Bool
    let userAuthenticationRequired: Bool
    let authPerUse: Bool
    let authenticationType: String
    let authEnforcedBySecureHardware: Bool
    let privateKeyFormatIsNull: Bool
    let privateKeyEncodedIsNull: Bool
    let errorCategory: String?
}

struct AgreementReport: Codable {
    let recipientProtocol: String
    let authenticated: Bool
    let agreementMatch: Bool
    let responseEnvelopeMatch: Bool
    let errorCategory: String?
}

struct CleanupReport: Codable {
    let probeKeyExisted: Bool
    let probeKeyDeleted: Bool
    let probeKeyAbsentAfterDelete: Bool
    let errorCategory: String?
}

struct PairingStorageReport: Codable {
    let noBackupStorage: Bool
    let qrFragmented: Bool
    let qrOutOfOrderReassembled: Bool
    let qrCorruptionRejected: Bool
    let qrTimeoutRejected: Bool
    let transcriptVerified: Bool
    let fingerprintMismatchRejected: Bool
    let cancellationRejected: Bool
    let confirmationCommitted: Bool
    let duplicateConfirmationRejected: Bool
    let atomicStateCreated: Bool
    let verifiedBeforeConsume: Bool
    let replayRejectedAfterReopen: Bool
    let wrongScopeRejected: Bool
    let missingStateRejectedAfterDelete: Bool
    let cleanupComplete: Bool
    let errorCategory: String?
}

struct SetWifiAutoListenArgs: Decodable { let enabled: Bool }
struct RevokePairingArgs: Decodable { let handle: String }
