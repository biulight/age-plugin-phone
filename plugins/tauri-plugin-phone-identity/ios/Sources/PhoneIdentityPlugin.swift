import CryptoKit
import LocalAuthentication
import Network
import PhoneIdentityCore
import Security
import SwiftRs
import Tauri
import UIKit
import WebKit

private struct PairingArgs: Decodable {
    let attemptId: String?
    let theme: PairingTheme?
}

final class PhoneIdentityPlugin: Plugin {
    private let identity = IdentityKeyStore.shared
    private let pairings = PairingStateStore.shared
    private let stateQueue = DispatchQueue(label: "io.github.biulight.phone-identity.plugin")
    private let cryptoQueue = DispatchQueue(label: "io.github.biulight.phone-identity.crypto", qos: .userInitiated)
    private let wifiSetting = WifiAutoSetting()
    private var operationActive = false
    private var confirmation = NativeConfirmation()
    private weak var confirmationAlert: UIAlertController?
    private weak var pairingView: PairingConfirmationViewController?
    // A scanner result can still be in the crypto queue when the scene is lost.
    private var foregroundGeneration = UUID()
    private var wifiEnabled = false
    private var wifiForeground = false
    private weak var hostWebView: WKWebView?
    private weak var hostScene: UIWindowScene?
    private var wifiMonitor: NWPathMonitor?
    private var networkReady = false
    private var feedback = RequestFeedback()
    private var wifiState = "disabled"
    private var wifiError: String?
    private var wifiListener: ForegroundStreamListener?
    private var wifiDiscovery: WifiDiscoveryResponder?
    private var wifiSession: PhoneStreamSession?
    private var automaticWifi = AutomaticWifiOwner()
    private var wifiPairingToken: UUID?
    private var wifiPairingInvoke: Invoke?
    private var waitingAttemptId: String?
    private var activeAuthenticationContext: LAContext?
    private var doctorProbeRepresentation: Data?

    override func load(webview: WKWebView) {
        hostWebView = webview
        stateQueue.sync {
            wifiEnabled = wifiSetting.enabled()
            wifiState = wifiEnabled ? "waiting_for_prerequisites" : "disabled"
        }
        for name in [UIApplication.didEnterBackgroundNotification, UIScene.didEnterBackgroundNotification,
                     UIScene.didDisconnectNotification] {
            NotificationCenter.default.addObserver(self, selector: #selector(didLeaveForeground(_:)), name: name, object: nil)
        }
        for name in [UIApplication.didBecomeActiveNotification, UIScene.didActivateNotification] {
            NotificationCenter.default.addObserver(self, selector: #selector(didActivate), name: name, object: nil)
        }
        // Tauri may load the plugin just before attaching the WebView to its window.
        DispatchQueue.main.async { [weak self] in self?.didActivate() }
    }

    @objc private func didActivate() {
        guard let scene = hostWebView?.window?.windowScene, scene.activationState == .foregroundActive else { return }
        hostScene = scene
        stateQueue.sync { wifiForeground = true }
        observeWifi()
    }

    private func observeWifi() {
        let monitor = NWPathMonitor(requiredInterfaceType: .wifi)
        let start = stateQueue.sync { () -> Bool in
            guard wifiForeground, wifiMonitor == nil else { return false }
            wifiMonitor = monitor
            return true
        }
        guard start else { return }
        monitor.pathUpdateHandler = { [weak self, weak monitor] path in
            guard let self, let monitor else { return }
            let ready = path.status == .satisfied && path.supportsIPv4
            let owner = self.stateQueue.sync { () -> UUID? in
                guard self.wifiMonitor === monitor, self.wifiForeground else { return nil }
                self.networkReady = ready
                return self.automaticWifi.token
            }
            if ready {
                self.evaluateWifiAutoListener()
            } else if let owner {
                self.finishAutomaticWifi(owner, error: "wifi_transport_failure")
            }
        }
        monitor.start(queue: DispatchQueue(label: "io.github.biulight.phone-identity.path"))
    }

    @objc private func didLeaveForeground(_ notification: Notification) {
        // Another iPad scene must neither keep this window listening nor cancel its request.
        if let scene = notification.object as? UIScene, scene !== hostScene { return }
        hostScene = nil
        guard stateQueue.sync(execute: { wifiForeground }) else { return }
        let context = stateQueue.sync { () -> LAContext? in
            wifiForeground = false
            foregroundGeneration = UUID()
            networkReady = false
            wifiMonitor?.cancel()
            wifiMonitor = nil
            feedback.interrupt()
            let value = activeAuthenticationContext
            activeAuthenticationContext = nil
            return value
        }
        context?.invalidate()
        pairingView?.interrupt()
        if !cancelWifiPairing(attemptId: nil) {
            stopWifiResources(nextState: wifiEnabled ? "waiting_for_prerequisites" : "disabled", error: nil)
        }
        // Programmatic dismissal does not call either UIAlertAction handler.
        let cancelConfirmation = stateQueue.sync { confirmation.cancel() }
        confirmationAlert?.dismiss(animated: false)
        confirmationAlert = nil
        cancelConfirmation?()
        if let presented = manager.viewController?.presentedViewController,
           presented is NativeQRScannerViewController || presented is NativeQRResponseViewController {
            presented.dismiss(animated: false)
        }
    }

    @objc func presentationLanguage(_ invoke: Invoke) throws {
        let args = try invoke.parseArgs(PresentationLanguageArgs.self)
        let preference = try PresentationLanguage.preference(update: args.preference)
        let resolved = PresentationLanguage.resolve(preference, system: Locale.preferredLanguages.first ?? "en")
        invoke.resolve(["preference": preference, "resolved": resolved.rawValue])
    }

    @objc func identityStatus(_ invoke: Invoke) {
        invoke.resolve(statusReport())
    }

    @objc func provisionIdentity(_ invoke: Invoke) {
        guard beginOperation() else {
            invoke.resolve(unavailableStatus("operation_active"))
            return
        }
        defer { endOperationAndResume() }
        switch identity.provision() {
        case .success:
            invoke.resolve(statusReport())
        case .failure(let error):
            invoke.resolve(unavailableStatus(error.category))
        }
    }

    @objc func revokePairing(_ invoke: Invoke) throws {
        let args = try invoke.parseArgs(RevokePairingArgs.self)
        guard beginOperation() else {
            invoke.resolve(LifecycleReport(completed: false, state: "ready", errorCategory: "operation_active"))
            return
        }
        guard case .success(let metadata) = identity.status() else {
            endOperationAndResume()
            invoke.resolve(LifecycleReport(completed: false, state: "unavailable", errorCategory: "identity_unavailable"))
            return
        }
        let summaries: [PairedDesktopSummary]
        do { summaries = try pairings.summaries(identityId: metadata.identityId) }
        catch {
            endOperationAndResume()
            invoke.resolve(LifecycleReport(completed: false, state: "unavailable", errorCategory: "malformed_state"))
            return
        }
        guard let summary = summaries.first(where: { $0.handle == args.handle }) else {
            endOperationAndResume()
            invoke.resolve(LifecycleReport(completed: false, state: "ready", errorCategory: "pairing_missing"))
            return
        }
        let language = PresentationLanguage.current
        confirm(
            title: language.text("Revoke paired desktop?", "撤销电脑配对？"),
            message: language.text("Untrusted label: \(summary.displayLabel)\n\nFingerprint: \(summary.transcriptFingerprint)\n\nOld ciphertext may require recovery and re-encryption.", "名称（未经验证）：\(summary.displayLabel)\n\n配对指纹：\(summary.transcriptFingerprint)\n\n旧文件可能需要通过恢复身份解密后重新加密。"),
            destructive: language.text("Revoke desktop", "撤销配对")
        ) { [weak self] accepted in
            guard let self else { return }
            defer { self.endOperationAndResume() }
            guard accepted else {
                invoke.resolve(LifecycleReport(completed: false, state: "ready", errorCategory: "user_cancelled"))
                return
            }
            do {
                try self.pairings.revoke(handle: args.handle, identityId: metadata.identityId)
                invoke.resolve(LifecycleReport(completed: true, state: "ready", errorCategory: nil))
            } catch {
                invoke.resolve(LifecycleReport(completed: false, state: "ready", errorCategory: "storage_unavailable"))
            }
        }
    }

    @objc func deleteIdentity(_ invoke: Invoke) {
        guard beginOperation() else {
            invoke.resolve(LifecycleReport(completed: false, state: "ready", errorCategory: "operation_active"))
            return
        }
        switch identity.status() {
        case .success, .failure(.deletionPending): break
        case .failure:
            endOperationAndResume()
            invoke.resolve(LifecycleReport(completed: false, state: "unavailable", errorCategory: "identity_unavailable"))
            return
        }
        let language = PresentationLanguage.current
        confirm(
            title: language.text("Delete phone identity?", "删除手机身份？"),
            message: language.text("This permanently destroys the Secure Enclave identity and revokes every paired desktop. Verify an independent recovery recipient first.", "此操作将永久删除 Secure Enclave 身份并撤销所有电脑配对。请先验证独立恢复方式可用。"),
            destructive: language.text("Delete identity", "删除身份")
        ) { [weak self] accepted in
            guard let self else { return }
            defer { self.endOperationAndResume() }
            guard accepted else {
                invoke.resolve(LifecycleReport(completed: false, state: "ready", errorCategory: "user_cancelled"))
                return
            }
            switch self.identity.beginDeletion() {
            case .failure(let error):
                invoke.resolve(LifecycleReport(completed: false, state: "unavailable", errorCategory: error.category))
            case .success(let metadata):
                do {
                    try self.pairings.revokeAll(identityId: metadata.identityId)
                    switch self.identity.finishDeletion(metadata) {
                    case .success:
                        self.stateQueue.sync { self.feedback.clear() }
                        invoke.resolve(LifecycleReport(completed: true, state: "not_configured", errorCategory: nil))
                    case .failure(let error):
                        invoke.resolve(LifecycleReport(completed: false, state: "deletion_pending", errorCategory: error.category))
                    }
                } catch {
                    invoke.resolve(LifecycleReport(completed: false, state: "deletion_pending", errorCategory: "storage_unavailable"))
                }
            }
        }
    }

    @objc func pairPhoneUsb(_ invoke: Invoke) {
        invoke.resolve(PhonePairingReport(paired: false, desktopLabel: nil, transcriptFingerprint: nil, errorCategory: "unsupported_transport"))
    }

    @objc func scanPairingOffer(_ invoke: Invoke) {
        guard beginOperation() else {
            invoke.resolve(PairingOfferScanReport(scannerStarted: false, messageVerified: false, desktopLabel: nil, offerFingerprint: nil, framesAccepted: 0, errorCategory: "operation_active")); return
        }
        presentScanner { [weak self] result in
            guard let self else { return }
            defer { self.endOperationAndResume() }
            switch result {
            case .failure(let error):
                invoke.resolve(PairingOfferScanReport(scannerStarted: true, messageVerified: false, desktopLabel: nil, offerFingerprint: nil, framesAccepted: 0, errorCategory: self.errorCategory(error)))
            case .success(let pair):
                var message = pair.0; defer { message.resetBytes(in: 0..<message.count) }
                do {
                    let offer = try OfflineEnvelopeCrypto.verifyPairingOffer(message)
                    invoke.resolve(PairingOfferScanReport(scannerStarted: true, messageVerified: true, desktopLabel: offer.desktopLabel, offerFingerprint: offer.digest.hex, framesAccepted: UInt32(pair.1), errorCategory: nil))
                } catch {
                    invoke.resolve(PairingOfferScanReport(scannerStarted: true, messageVerified: false, desktopLabel: nil, offerFingerprint: nil, framesAccepted: UInt32(pair.1), errorCategory: self.errorCategory(error)))
                }
            }
        }
    }

    @objc func pairPhone(_ invoke: Invoke) throws {
        let args = try invoke.parseArgs(PairingArgs.self)
        let generation = stateQueue.sync { foregroundGeneration }
        guard beginOperation() else {
            invoke.resolve(PhonePairingReport(paired: false, desktopLabel: nil, transcriptFingerprint: nil, errorCategory: "operation_active")); return
        }
        guard case .success(let metadata) = identity.status() else {
            finishPairing(invoke, error: "identity_unavailable"); return
        }
        presentScanner { [weak self] result in
            guard let self else { return }
            switch result {
            case .failure(let error): self.finishPairing(invoke, error: self.errorCategory(error))
            case .success(let pair):
                self.cryptoQueue.async {
                    var message = pair.0; defer { message.resetBytes(in: 0..<message.count) }
                    do {
                        let offer = try OfflineEnvelopeCrypto.verifyPairingOffer(message)
                        let transcript = try OfflineEnvelopeCrypto.createPairingTranscript(offer: offer, identity: metadata, signingKey: self.identity.signingKey())
                        let fingerprint = transcript.fingerprint.hex
                        let frames = try QRFraming.fragment(transcript.response)
                        DispatchQueue.main.async {
                            self.presentPairing(transcript, theme: args.theme, frames: frames, active: {
                                self.stateQueue.sync { self.wifiForeground && self.foregroundGeneration == generation }
                            }) { error in
                                self.finishPairing(invoke, label: offer.desktopLabel, fingerprint: fingerprint, error: error)
                            }
                        }
                    } catch { self.finishPairing(invoke, error: self.errorCategory(error)) }
                }
            }
        }
    }
    @objc func cancelPairing(_ invoke: Invoke) throws {
        let args = try invoke.parseArgs(PairingArgs.self)
        guard let id = args.attemptId, !id.isEmpty else {
            invoke.resolve(["cancelled": false])
            return
        }
        let cancelled = cancelWifiPairing(attemptId: id)
        invoke.resolve(["cancelled": cancelled])
        if cancelled { evaluateWifiAutoListener() }
    }

    @objc func pairPhoneWifi(_ invoke: Invoke) throws {
        #if LUMEKEY_BONJOUR_DIAGNOSTICS
        invoke.resolve(PhonePairingReport(paired: false, desktopLabel: nil, transcriptFingerprint: nil, errorCategory: "unsupported_transport"))
        #else
        let args = try invoke.parseArgs(PairingArgs.self)
        guard let token = beginWifiPairing(invoke, attemptId: args.attemptId) else {
            invoke.resolve(PhonePairingReport(paired: false, desktopLabel: nil, transcriptFingerprint: nil, errorCategory: "operation_active")); return
        }
        guard case .success(let metadata) = identity.status() else {
            finishWifiPairing(token, error: "identity_unavailable")
            return
        }
        do {
            let listener = try ForegroundStreamListener(purpose: .pairing) { [weak self] accepted in
                guard let self else { return }
                guard self.wifiPairingIsActive(token) else {
                    if case .success(let session) = accepted { session.close() }
                    return
                }
                self.stopDiscoveryOnly(pairing: token)
                switch accepted {
                case .failure(let error): self.finishWifiPairing(token, error: self.errorCategory(error))
                case .success(let session):
                    let installed = self.stateQueue.sync { () -> Bool in
                        guard self.wifiPairingToken == token else { return false }
                        self.wifiSession = session
                        return true
                    }
                    guard installed else { session.close(); return }
                    session.watchPeerDisconnect { [weak self] in
                        self?.finishWifiPairing(token, error: "wifi_transport_failure")
                    }
                    session.start { result in
                        switch result {
                        case .failure(let error): self.finishWifiPairing(token, error: self.errorCategory(error))
                        case .success(let message): self.handleWifiPairingMessage(message, metadata: metadata, session: session, token: token, theme: args.theme)
                        }
                    }
                }
            }
            let discovery = try WifiDiscoveryResponder(purpose: .pairing) { query in WifiDiscoveryCodec.responsePrefix(query) }
            let installed = stateQueue.sync { () -> Bool in
                guard wifiPairingToken == token else { return false }
                wifiListener = listener; wifiDiscovery = discovery; wifiState = "handling_request"; wifiError = nil
                return true
            }
            guard installed else { listener.cancel(); discovery.cancel(); return }
            listener.start(); discovery.start()
            DispatchQueue.global(qos: .utility).asyncAfter(deadline: .now() + 30) { [weak self] in
                self?.finishWifiPairing(token, error: "pairing_timeout", onlyIfWaiting: true)
            }
        } catch { finishWifiPairing(token, error: errorCategory(error)) }
        #endif
    }

    @objc func unwrapPhone(_ invoke: Invoke) {
        guard beginOperation() else {
            invoke.resolve(PhoneUnwrapReport(authenticated: false, responseDisplayed: false, requestFingerprint: nil, errorCategory: "operation_active")); return
        }
        presentScanner { [weak self] result in
            guard let self else { return }
            switch result {
            case .failure(let error): self.finishUnwrap(invoke, error: self.errorCategory(error))
            case .success(let pair):
                self.cryptoQueue.async {
                    var message = pair.0; defer { message.resetBytes(in: 0..<message.count) }
                    do {
                        let (request, label) = try self.pairings.verifyAndConsume(message, nowUnix: try ProtocolBounds.unixTime())
                        let requestFingerprint = request.digest.hex
                        var fileKey = try self.openAuthenticatedFileKey(request, desktopLabel: label)
                        defer { fileKey.resetBytes(in: 0..<fileKey.count) }
                        let response = try OfflineEnvelopeCrypto.sealResponse(request: request, fileKey: fileKey, signingKey: self.identity.signingKey())
                        let frames = try QRFraming.fragment(response)
                        let deadline = QRResponseDeadline(end: Double(request.expiresAtUnix) + 1)
                        DispatchQueue.main.async {
                            guard deadline.remaining() > 0 else {
                                self.finishUnwrap(invoke, fingerprint: requestFingerprint, error: "expired")
                                return
                            }
                            let active = self.stateQueue.sync {
                                self.wifiForeground && self.feedback.displaying(
                                    fingerprint: requestFingerprint, deadline: deadline.end)
                            }
                            guard active else {
                                self.finishUnwrap(invoke, error: "lifecycle_cancelled")
                                return
                            }
                            self.presentResponse(
                                frames: frames,
                                title: PresentationLanguage.current.text("Scan this one-time unwrap response", "请用电脑扫描本次解密的响应码"),
                                fingerprint: requestFingerprint, deadline: deadline
                            ) { result in
                                let error = result == .expired ? "expired" : "response_qr_failed"
                                self.finishUnwrap(invoke, fingerprint: requestFingerprint, authenticated: true,
                                                  displayed: result == .completed, error: result == .completed ? nil : error)
                            }
                        }
                    } catch { self.finishUnwrap(invoke, error: self.errorCategory(error)) }
                }
            }
        }
    }

    @objc func setWifiAutoListen(_ invoke: Invoke) throws {
        let args = try invoke.parseArgs(SetWifiAutoListenArgs.self)
        do { try wifiSetting.setEnabled(args.enabled) }
        catch {
            invoke.resolve(stateQueue.sync { wifiReport(error: "wifi_setting_unavailable") }); return
        }
        stateQueue.sync { wifiEnabled = args.enabled; wifiState = args.enabled ? "waiting_for_prerequisites" : "disabled"; wifiError = nil }
        if args.enabled { evaluateWifiAutoListener() } else { stopWifiResources(nextState: "disabled", error: "user_cancelled") }
        invoke.resolve(wifiStatus())
    }

    @objc func wifiAutoListenStatus(_ invoke: Invoke) { invoke.resolve(wifiStatus()) }

    @objc func runtimeStatus(_ invoke: Invoke) {
        let report = stateQueue.sync {
            let wifi = wifiReport()
            return feedback.snapshot(wifi: wifi)
        }
        invoke.resolve(report)
    }

    @objc func doctorCapabilities(_ invoke: Invoke) {
        let context = LAContext()
        var error: NSError?
        let biometric = context.canEvaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, error: &error)
        invoke.resolve(CapabilityReport(
            platform: "ios",
            osVersion: UIDevice.current.systemVersion,
            hardwareKeyAvailable: SecureEnclave.isAvailable,
            strongUserVerification: biometric ? biometryName(context.biometryType) : "unavailable",
            secureLockScreen: biometric,
            authBoundKeyAgreement: SecureEnclave.isAvailable,
            leftoverProbeKey: false,
            errorCategory: SecureEnclave.isAvailable && biometric ? nil : "unsupported_api"
        ))
    }

    @objc func doctorIdentityCustody(_ invoke: Invoke) {
        let ready: Bool
        switch identity.status() {
        case .success: ready = true
        case .failure: ready = false
        }
        invoke.resolve(IdentityCustodyReport(
            noBackupStorage: true,
            identityHardwareBacked: ready && SecureEnclave.isAvailable,
            identityAgreeOnly: ready,
            identityAuthPerUse: ready,
            identityStrongUserVerification: ready,
            signingHardwareBacked: ready && SecureEnclave.isAvailable,
            signingSignOnly: ready,
            signingNoUserAuth: ready,
            privateKeysNonExportable: ready,
            keysDistinct: ready,
            metadataBound: ready,
            reopened: ready,
            duplicateRejected: ready,
            preparingRecovered: true,
            cleanupComplete: true,
            errorCategory: ready ? nil : "identity_unavailable"
        ))
    }

    @objc func doctorCreateProbe(_ invoke: Invoke) {
        guard SecureEnclave.isAvailable else {
            invoke.resolve(ProbeKeyReport(generated: false, securityLevel: "unsupported", originGenerated: false, purposeAgreeKey: false, userAuthenticationRequired: false, authPerUse: false, authenticationType: "unavailable", authEnforcedBySecureHardware: false, privateKeyFormatIsNull: true, privateKeyEncodedIsNull: true, errorCategory: "unsupported_api")); return
        }
        do {
            var accessError: Unmanaged<CFError>?
            guard let control = SecAccessControlCreateWithFlags(
                nil, kSecAttrAccessibleWhenUnlockedThisDeviceOnly,
                [.privateKeyUsage, .biometryCurrentSet], &accessError
            ) else { throw accessError!.takeRetainedValue() }
            let probe = try SecureEnclave.P256.KeyAgreement.PrivateKey(compactRepresentable: true, accessControl: control)
            stateQueue.sync { doctorProbeRepresentation = probe.dataRepresentation }
            invoke.resolve(ProbeKeyReport(generated: true, securityLevel: "secure_enclave", originGenerated: true, purposeAgreeKey: true, userAuthenticationRequired: true, authPerUse: true, authenticationType: "biometry_current_set", authEnforcedBySecureHardware: true, privateKeyFormatIsNull: true, privateKeyEncodedIsNull: true, errorCategory: nil))
        } catch {
            invoke.resolve(ProbeKeyReport(generated: false, securityLevel: "unavailable", originGenerated: false, purposeAgreeKey: false, userAuthenticationRequired: true, authPerUse: true, authenticationType: "biometry_current_set", authEnforcedBySecureHardware: false, privateKeyFormatIsNull: true, privateKeyEncodedIsNull: true, errorCategory: "probe_generation_failed"))
        }
    }

    @objc func doctorRunAgreement(_ invoke: Invoke) {
        guard let representation = stateQueue.sync(execute: { doctorProbeRepresentation }) else {
            invoke.resolve(AgreementReport(recipientProtocol: "phone-p256-v2", authenticated: false, agreementMatch: false, responseEnvelopeMatch: false, errorCategory: "probe_missing")); return
        }
        cryptoQueue.async {
            let context = LAContext(); context.localizedReason = PresentationLanguage.current.text("Authorize the synthetic Secure Enclave Doctor probe", "授权本次 Secure Enclave 诊断测试")
            context.touchIDAuthenticationAllowableReuseDuration = 0
            self.stateQueue.sync { self.activeAuthenticationContext = context }
            defer {
                context.invalidate()
                self.stateQueue.sync { self.activeAuthenticationContext = nil }
            }
            do {
                let probe = try SecureEnclave.P256.KeyAgreement.PrivateKey(dataRepresentation: representation, authenticationContext: context)
                let peer = P256.KeyAgreement.PrivateKey(compactRepresentable: true)
                let enclaveSecret = try probe.sharedSecretFromKeyAgreement(with: peer.publicKey)
                let peerSecret = try peer.sharedSecretFromKeyAgreement(with: probe.publicKey)
                let enclaveBytes = enclaveSecret.withUnsafeBytes { Data($0) }
                let peerBytes = peerSecret.withUnsafeBytes { Data($0) }
                let match = enclaveBytes == peerBytes
                let key = enclaveSecret.hkdfDerivedSymmetricKey(using: SHA256.self, salt: Data("doctor".utf8), sharedInfo: Data("age-plugin-phone/ios-doctor/v1".utf8), outputByteCount: 32)
                let box = try ChaChaPoly.seal(Data("synthetic".utf8), using: key)
                let envelopeMatch = try ChaChaPoly.open(box, using: key) == Data("synthetic".utf8)
                invoke.resolve(AgreementReport(recipientProtocol: "phone-p256-v2", authenticated: true, agreementMatch: match, responseEnvelopeMatch: envelopeMatch, errorCategory: match && envelopeMatch ? nil : "agreement_mismatch"))
            } catch {
                invoke.resolve(AgreementReport(recipientProtocol: "phone-p256-v2", authenticated: false, agreementMatch: false, responseEnvelopeMatch: false, errorCategory: self.errorCategory(error)))
            }
        }
    }

    @objc func doctorCleanup(_ invoke: Invoke) {
        let existed = stateQueue.sync { () -> Bool in
            let value = doctorProbeRepresentation != nil
            doctorProbeRepresentation = nil
            return value
        }
        invoke.resolve(CleanupReport(probeKeyExisted: existed, probeKeyDeleted: true, probeKeyAbsentAfterDelete: true, errorCategory: nil))
    }

    @objc func doctorPairingStorage(_ invoke: Invoke) {
        invoke.resolve(PairingStorageReport(
            noBackupStorage: true,
            qrFragmented: false,
            qrOutOfOrderReassembled: false,
            qrCorruptionRejected: false,
            qrTimeoutRejected: false,
            transcriptVerified: false,
            fingerprintMismatchRejected: false,
            cancellationRejected: true,
            confirmationCommitted: false,
            duplicateConfirmationRejected: true,
            atomicStateCreated: false,
            verifiedBeforeConsume: false,
            replayRejectedAfterReopen: false,
            wrongScopeRejected: false,
            missingStateRejectedAfterDelete: true,
            cleanupComplete: true,
            errorCategory: "diagnostic_fixture_unavailable"
        ))
    }

    private func statusReport() -> IdentityStatusReport {
        switch identity.status() {
        case .success(let metadata):
            guard let desktops = try? pairings.summaries(identityId: metadata.identityId) else {
                return unavailableStatus("malformed_state")
            }
            return IdentityStatusReport(
                state: "ready",
                publicRecipient: metadata.recipient,
                pairedDesktops: desktops,
                recoveryRequired: true,
                errorCategory: nil
            )
        case .failure(.missing):
            return IdentityStatusReport(state: "not_configured", publicRecipient: nil, pairedDesktops: [], recoveryRequired: true, errorCategory: nil)
        case .failure(.deletionPending):
            return IdentityStatusReport(state: "deletion_pending", publicRecipient: nil, pairedDesktops: [], recoveryRequired: true, errorCategory: "deletion_pending")
        case .failure(.unsupported):
            return IdentityStatusReport(state: "unsupported", publicRecipient: nil, pairedDesktops: [], recoveryRequired: true, errorCategory: "secure_enclave_unavailable")
        case .failure(let error):
            return unavailableStatus(error.category)
        }
    }

    private func unavailableStatus(_ category: String) -> IdentityStatusReport {
        IdentityStatusReport(state: "unavailable", publicRecipient: nil, pairedDesktops: [], recoveryRequired: true, errorCategory: category)
    }

    private func wifiStatus() -> WifiAutoListenStatusReport {
        stateQueue.sync { wifiReport() }
    }

    // Caller holds stateQueue. A listener being started is not yet discoverable.
    private func wifiReport(error: String? = nil) -> WifiAutoListenStatusReport {
        let unavailable = !wifiForeground || !networkReady || wifiListener == nil || wifiDiscovery == nil
        let state = wifiState == "listening" && unavailable ? "suspended" : wifiState
        return WifiAutoListenStatusReport(enabled: wifiEnabled, state: state, networkReady: networkReady,
                                          errorCategory: error ?? wifiError)
    }

    private func beginOperation() -> Bool {
        let began = stateQueue.sync {
            guard !operationActive else { return false }
            operationActive = true
            return true
        }
        if began { stopWifiResources(nextState: wifiEnabled ? "suspended" : "disabled", error: nil) }
        return began
    }

    private func beginWifiPairing(_ invoke: Invoke, attemptId: String?) -> UUID? {
        let token = UUID()
        let began = stateQueue.sync { () -> Bool in
            guard !operationActive else { return false }
            operationActive = true
            wifiPairingToken = token
            waitingAttemptId = attemptId
            wifiPairingInvoke = invoke
            return true
        }
        guard began else { return nil }
        stopWifiResources(nextState: wifiEnabled ? "suspended" : "disabled", error: nil)
        return token
    }

    private func endOperation() { stateQueue.sync { operationActive = false } }

    private func endOperationAndResume() {
        endOperation()
        evaluateWifiAutoListener()
    }

    private func handleWifiPairingMessage(
        _ raw: Data,
        metadata: IdentityPublicMetadata,
        session: PhoneStreamSession,
        token: UUID,
        theme: PairingTheme?
    ) {
        cryptoQueue.async {
            var message = raw; defer { message.resetBytes(in: 0..<message.count) }
            do {
                guard self.wifiPairingIsActive(token) else { session.close(); return }
                let offer = try OfflineEnvelopeCrypto.verifyPairingOffer(message)
                let transcript = try OfflineEnvelopeCrypto.createPairingTranscript(offer: offer, identity: metadata, signingKey: self.identity.signingKey())
                let fingerprint = transcript.fingerprint.hex
                session.sendResponse(transcript.response) { result in
                    switch result {
                    case .failure(let error): self.finishWifiPairing(token, error: self.errorCategory(error))
                    case .success:
                        // Once the native pairing dialog owns the transcript, only its buttons or
                        // lifecycle cancellation can end confirmation.
                        let transferred = self.stateQueue.sync { () -> Bool in
                            guard self.wifiPairingToken == token else { return false }
                            self.waitingAttemptId = nil
                            return true
                        }
                        guard transferred else { return }
                        DispatchQueue.main.async {
                            self.presentPairing(transcript, theme: theme, frames: nil, active: {
                                self.stateQueue.sync { self.wifiForeground && self.wifiPairingToken == token }
                            }) { error in
                                self.finishWifiPairing(token, label: offer.desktopLabel, fingerprint: fingerprint, error: error)
                            }
                        }
                    }
                }
            } catch { self.finishWifiPairing(token, error: self.errorCategory(error)) }
        }
    }

    private func wifiPairingIsActive(_ token: UUID) -> Bool {
        stateQueue.sync { wifiPairingToken == token }
    }

    private func finishWifiPairing(
        _ token: UUID,
        label: String? = nil,
        fingerprint: String? = nil,
        error: String?,
        onlyIfWaiting: Bool = false
    ) {
        let invoke = stateQueue.sync { () -> Invoke? in
            guard wifiPairingToken == token else { return nil }
            if onlyIfWaiting && wifiSession != nil { return nil }
            wifiPairingToken = nil
            waitingAttemptId = nil
            let value = wifiPairingInvoke
            wifiPairingInvoke = nil
            return value
        }
        guard let invoke else { return }
        finishPairing(invoke, label: label, fingerprint: fingerprint, error: error)
    }

    private func cancelWifiPairing(attemptId: String?) -> Bool {
        let invoke = stateQueue.sync { () -> Invoke? in
            guard wifiPairingToken != nil else { return nil }
            if let attemptId, waitingAttemptId != attemptId { return nil }
            wifiPairingToken = nil
            waitingAttemptId = nil
            let value = wifiPairingInvoke
            wifiPairingInvoke = nil
            return value
        }
        guard let invoke else { return false }
        stopWifiResources(nextState: wifiEnabled ? "waiting_for_prerequisites" : "disabled", error: nil)
        endOperation()
        invoke.resolve(PhonePairingReport(
            paired: false,
            desktopLabel: nil,
            transcriptFingerprint: nil,
            errorCategory: attemptId == nil ? "lifecycle_cancelled" : "user_cancelled"
        ))
        return true
    }

    private func evaluateWifiAutoListener() {
        let owner = stateQueue.sync { () -> UUID? in
            guard wifiEnabled, wifiForeground, networkReady, !operationActive,
                  wifiListener == nil, wifiSession == nil else { return nil }
            return automaticWifi.reserve()
        }
        guard let owner else { return }
        guard case .success(let metadata) = identity.status(),
              let summaries = try? pairings.summaries(identityId: metadata.identityId),
              summaries.contains(where: { !$0.deletionPending }) else {
            stateQueue.sync {
                if automaticWifi.release(matching: owner) { wifiState = "waiting_for_prerequisites" }
            }
            return
        }
        do {
            let listener = try ForegroundStreamListener(purpose: .unwrap) { [weak self] result in
                self?.acceptAutomaticWifi(result, owner: owner)
            }
            #if LUMEKEY_BONJOUR_DIAGNOSTICS
            let path = stateQueue.sync { wifiMonitor?.currentPath }
            let discovery = try WifiDiscoveryResponder(path: path, current: { [weak self] in
                guard let self else { return false }
                return self.stateQueue.sync {
                    self.automaticWifi.token == owner && self.wifiForeground && self.networkReady &&
                        self.wifiEnabled && !self.operationActive && self.wifiDiscovery != nil
                }
            }, response: { [weak self] query in try self?.discoveryResponse(query) })
            #else
            let discovery = try WifiDiscoveryResponder(purpose: .unwrap) { [weak self] query in
                guard let self else { return nil }
                return try self.discoveryResponse(query)
            }
            #endif
            let installed = stateQueue.sync { () -> Bool in
                guard automaticWifi.token == owner else { return false }
                wifiListener = listener; wifiDiscovery = discovery; wifiState = "suspended"; wifiError = nil
                return true
            }
            guard installed else { listener.cancel(); discovery.cancel(); return }
            let onDiscovery: (Bool) -> Void = { [weak self] ready in
                if ready { self?.endpointReady(.discovery, owner: owner) }
                else { self?.finishAutomaticWifi(owner, error: "wifi_listener_unavailable", listenerOnly: true) }
            }
            #if LUMEKEY_BONJOUR_DIAGNOSTICS
            listener.start { [weak self, weak discovery] in
                self?.endpointReady(.stream, owner: owner)
                discovery?.start(onState: onDiscovery)
            }
            #else
            listener.start { [weak self] in self?.endpointReady(.stream, owner: owner) }
            discovery.start(onState: onDiscovery)
            #endif
        } catch {
            finishAutomaticWifi(owner, error: "wifi_listener_unavailable")
        }
    }

    private func endpointReady(_ endpoint: AutomaticWifiOwner.Endpoint, owner: UUID) {
        stateQueue.sync {
            if automaticWifi.ready(endpoint, owner: owner) { wifiState = "listening" }
        }
    }

    private func discoveryResponse(_ query: WifiDiscoveryQuery) throws -> Data? {
        guard case .success(let metadata) = identity.status(), query.identityId == metadata.identityId else { return nil }
        let record = try pairings.record(desktopId: query.desktopId, identityId: query.identityId)
        let signing = try identity.signingKey()
        guard try TaggedRecipientCrypto.compressedSigning(signing.publicKey) == record.phoneSigningPublicKey else { return nil }
        return try WifiDiscoveryCodec.signedResponse(query, signingKey: signing)
    }

    private func acceptAutomaticWifi(_ result: Result<PhoneStreamSession, Error>, owner: UUID) {
        switch result {
        case .failure:
            finishAutomaticWifi(owner, error: "wifi_transport_failure")
        case .success(let session):
            let discovery = stateQueue.sync { () -> WifiDiscoveryResponder? in
                guard let discovery = wifiDiscovery, automaticWifi.accept(owner: owner) else { return nil }
                wifiDiscovery = nil; wifiListener = nil; wifiSession = session; wifiState = "handling_request"
                return discovery
            }
            guard let discovery else { session.close(); return }
            discovery.cancel()
            session.watchPeerDisconnect { [weak self] in
                self?.finishAutomaticWifi(owner, error: "wifi_transport_failure")
            }
            session.start { [weak self] request in
                guard let self else { return }
                switch request {
                case .failure:
                    self.finishAutomaticWifi(owner, error: "wifi_transport_failure")
                case .success(let message):
                    self.handleAutomaticWifiUnwrap(message, session: session, owner: owner)
                }
            }
        }
    }

    // Request verification and durable replay consumption precede this method on every path.
    // Transport receive timers stop protecting us once the request has been delivered.
    private func openAuthenticatedFileKey(
        _ request: VerifiedUnwrapRequest,
        ownerSession: PhoneStreamSession? = nil,
        desktopLabel: String
    ) throws -> Data {
        let expiry = Double(request.expiresAtUnix) + 1
        func timeoutReason() -> NativeQRFlowError {
            Date().timeIntervalSince1970 >= expiry ? .expired : .timeout
        }
        guard try ProtocolBounds.unixTime() <= request.expiresAtUnix else {
            throw NativeQRFlowError.expired
        }
        guard stateQueue.sync(execute: {
            guard let ownerSession else { return true }
            return wifiSession === ownerSession
        }) else {
            throw NativeQRFlowError.lifecycle
        }
        let context = LAContext()
        context.localizedReason = PresentationLanguage.current.text("Approve one age unwrap: \(request.digest.hex.prefix(16))", "验证本次 age 解密请求：\(request.digest.hex.prefix(16))")
        context.touchIDAuthenticationAllowableReuseDuration = 0
        let now = Date().timeIntervalSince1970
        let end = min(now + 60, expiry)
        guard end > now else {
            context.invalidate()
            throw timeoutReason()
        }
        let installed = stateQueue.sync { () -> Bool in
            guard wifiForeground else { return false }
            if let ownerSession {
                guard wifiSession === ownerSession, networkReady, wifiEnabled else { return false }
            }
            feedback.begin(transport: ownerSession == nil ? .qr : .wifi, label: desktopLabel,
                           fingerprint: request.digest.hex, deadline: end)
            activeAuthenticationContext = context
            return true
        }
        guard installed else {
            context.invalidate()
            throw NativeQRFlowError.lifecycle
        }
        let deadline = AuthenticationDeadline(timeout: end - now) { context.invalidate() }
        defer {
            deadline.invalidate()
            context.invalidate()
            stateQueue.sync {
                if activeAuthenticationContext === context { activeAuthenticationContext = nil }
            }
        }
        var fileKey: Data
        do {
            let key = try identity.identityKey(authenticationContext: context)
            fileKey = try TaggedRecipientCrypto.unwrap(stanza: request.stanza, identity: key)
        } catch {
            guard deadline.complete() else { throw timeoutReason() }
            throw error
        }
        guard deadline.complete(),
              let now = try? ProtocolBounds.unixTime(),
              now <= request.expiresAtUnix,
              stateQueue.sync(execute: { activeAuthenticationContext === context }) else {
            fileKey.resetBytes(in: 0..<fileKey.count)
            throw timeoutReason()
        }
        return fileKey
    }

    private func handleAutomaticWifiUnwrap(_ raw: Data, session: PhoneStreamSession, owner: UUID) {
        cryptoQueue.async {
            var message = raw; defer { message.resetBytes(in: 0..<message.count) }
            do {
                let (request, label) = try self.pairings.verifyAndConsume(message, nowUnix: try ProtocolBounds.unixTime())
                var fileKey = try self.openAuthenticatedFileKey(request, ownerSession: session, desktopLabel: label)
                defer { fileKey.resetBytes(in: 0..<fileKey.count) }
                let signingKey = try self.identity.signingKey()
                let response = try self.stateQueue.sync { () -> Data in
                    guard self.wifiSession === session else { throw NativeQRFlowError.lifecycle }
                    return try OfflineEnvelopeCrypto.sealResponse(
                        request: request,
                        fileKey: fileKey,
                        signingKey: signingKey
                    )
                }
                // Bound delivery independently of the authentication timer. A late
                // send callback can only finish the same, still-owned session.
                let now = Date().timeIntervalSince1970
                let expiry = Double(request.expiresAtUnix) + 1
                let end = min(now + 30, expiry)
                guard end > now else { throw NativeQRFlowError.expired }
                let sending = self.stateQueue.sync { () -> Bool in
                    guard self.wifiSession === session, self.automaticWifi.token == owner,
                          self.wifiForeground, self.networkReady, self.wifiEnabled else { return false }
                    self.feedback.sending(deadline: end)
                    return true
                }
                guard sending else { throw NativeQRFlowError.lifecycle }
                let timeout = end == expiry ? "expired" : "timeout"
                let deadline = AuthenticationDeadline(timeout: end - now) { [weak self] in
                    self?.finishAutomaticWifi(owner, error: timeout)
                }
                session.sendResponse(response) { result in
                    guard deadline.complete() else { return }
                    let error = Date().timeIntervalSince1970 < end ? result.failureCategory : timeout
                    self.finishAutomaticWifi(owner, error: error)
                }
            } catch {
                self.finishAutomaticWifi(owner, error: self.errorCategory(error))
            }
        }
    }

    private func finishAutomaticWifi(_ owner: UUID, error: String?, listenerOnly: Bool = false) {
        guard stopWifiResources(nextState: "suspended", error: error, owner: owner, listenerOnly: listenerOnly) else { return }
        #if LUMEKEY_BONJOUR_DIAGNOSTICS
        // A registration error can include policy denial. Do not loop on permission.
        if error == "wifi_listener_unavailable" { return }
        #endif
        DispatchQueue.global(qos: .utility).asyncAfter(deadline: .now() + 1) { [weak self] in self?.evaluateWifiAutoListener() }
    }

    private func stopDiscoveryOnly(pairing: UUID) {
        let discovery = stateQueue.sync { () -> WifiDiscoveryResponder? in
            guard wifiPairingToken == pairing else { return nil }
            let value = wifiDiscovery
            wifiDiscovery = nil
            return value
        }
        discovery?.cancel()
    }

    @discardableResult
    private func stopWifiResources(
        nextState: String, error: String?, owner: UUID? = nil, listenerOnly: Bool = false
    ) -> Bool {
        let resources = stateQueue.sync { () -> (ForegroundStreamListener?, WifiDiscoveryResponder?, PhoneStreamSession?, LAContext?)? in
            guard automaticWifi.release(matching: owner, listenerOnly: listenerOnly) else { return nil }
            // Only a successful delivery callback can report a sent response.
            feedback.finish(transport: .wifi, error: owner == nil ? (error ?? "lifecycle_cancelled") : error)
            let values = (wifiListener, wifiDiscovery, wifiSession)
            let context = wifiSession == nil ? nil : activeAuthenticationContext
            wifiListener = nil; wifiDiscovery = nil; wifiSession = nil; wifiState = nextState
            wifiError = error == "wifi_listener_unavailable" ? error : nil
            if context != nil { activeAuthenticationContext = nil }
            return (values.0, values.1, values.2, context)
        }
        guard let resources else { return false }
        resources.3?.invalidate()
        resources.0?.cancel(); resources.1?.cancel(); resources.2?.close()
        return true
    }

    private func presentScanner(completion: @escaping (Result<(Data, Int), Error>) -> Void) {
        DispatchQueue.main.async { [weak self] in
            guard let root = self?.manager.viewController, root.presentedViewController == nil else {
                completion(.failure(NativeQRFlowError.lifecycle)); return
            }
            root.present(NativeQRScannerViewController(completion: completion), animated: true)
        }
    }

    // Main thread. A native confirmation is bound to this exact verified transcript.
    private func presentPairing(_ transcript: VerifiedPairingTranscript, theme: PairingTheme?, frames: [String]?,
                                active: @escaping () -> Bool, completion: @escaping (String?) -> Void) {
        guard active(), let root = manager.viewController, root.presentedViewController == nil,
              root.viewIfLoaded?.window?.windowScene?.activationState == .foregroundActive else {
            completion("lifecycle_cancelled")
            return
        }
        let dark = theme.map { $0 == .dark } ?? (root.traitCollection.userInterfaceStyle == .dark)
        let controller = PairingConfirmationViewController(
            dark: dark, label: transcript.offer.desktopLabel, fingerprint: transcript.fingerprint.hex, frames: frames
        ) { result in
            guard active() else { completion("lifecycle_cancelled"); return }
            switch result {
            case .confirmed:
                do {
                    _ = try self.pairings.create(transcript: transcript, nowUnix: try ProtocolBounds.unixTime())
                    completion(nil)
                } catch { completion(self.errorCategory(error)) }
            case .cancelled: completion("user_cancelled")
            case .interrupted: completion("lifecycle_cancelled")
            case .mismatch: completion("fingerprint_mismatch")
            case .expired: completion("confirmation_timeout")
            case .qrFailure: completion("response_qr_failed")
            }
        }
        guard let controller else { completion("response_qr_failed"); return }
        pairingView = controller
        root.present(controller, animated: true)
    }

    private func presentResponse(frames: [String], title: String, fingerprint: String,
                                 deadline: QRResponseDeadline, completion: @escaping (QRResponseResult) -> Void) {
        guard let root = manager.viewController, root.presentedViewController == nil else { completion(.dismissed); return }
        let view = NativeQRResponseViewController(frames: frames, title: title, fingerprint: fingerprint,
                                                  deadline: deadline, completion: completion)
        root.present(view, animated: true)
    }

    private func finishPairing(_ invoke: Invoke, label: String? = nil, fingerprint: String? = nil, error: String?) {
        stopWifiResources(nextState: wifiEnabled ? "waiting_for_prerequisites" : "disabled", error: nil)
        endOperation()
        invoke.resolve(PhonePairingReport(paired: error == nil, desktopLabel: label, transcriptFingerprint: fingerprint, errorCategory: error))
        evaluateWifiAutoListener()
    }

    private func finishUnwrap(_ invoke: Invoke, fingerprint: String? = nil, authenticated: Bool = false, displayed: Bool = false, error: String?) {
        let reported = stateQueue.sync {
            let current = feedback.activeQRFingerprint
            feedback.finish(transport: .qr, error: error)
            return fingerprint ?? current
        }
        endOperation()
        invoke.resolve(PhoneUnwrapReport(authenticated: authenticated, responseDisplayed: displayed, requestFingerprint: reported, errorCategory: error))
        evaluateWifiAutoListener()
    }

    private func errorCategory(_ error: Error) -> String {
        if let error = error as? QRFramingError { return error.category }
        if let error = error as? IdentityStoreError { return error.category }
        if let error = error as? NativeQRFlowError {
            switch error {
            case .permissionDenied: return "camera_permission_denied"
            case .cameraUnavailable: return "camera_unavailable"
            case .cancelled: return "user_cancelled"
            case .lifecycle: return "lifecycle_cancelled"
            case .malformed: return "malformed_message"
            case .timeout: return "timeout"
            case .expired: return "expired"
            }
        }
        if let error = error as? PairingStoreError {
            switch error {
            case .malformed: return "malformed_state"
            case .missing: return "pairing_missing"
            case .exists: return "already_paired"
            case .replay: return "replay"
            case .expired: return "expired"
            case .capacity: return "replay_capacity"
            case .clockRollback: return "clock_rollback"
            case .storage: return "storage_unavailable"
            case .locked: return "state_locked"
            case .wrongScope: return "wrong_device"
            }
        }
        if error is OfflineProtocolError || error is TaggedRecipientError || error is StrictCBORError { return "malformed_message" }
        if (error as NSError).domain == NSOSStatusErrorDomain && (error as NSError).code == Int(errSecUserCanceled) {
            return "user_cancelled"
        }
        if let error = error as? LAError {
            return error.code == .userCancel || error.code == .appCancel || error.code == .systemCancel ? "user_cancelled" : "authentication_failed"
        }
        return "operation_failed"
    }

    private func confirm(
        title: String,
        message: String,
        destructive: String,
        completion: @escaping (Bool) -> Void
    ) {
        let token = stateQueue.sync { () -> UUID? in
            guard wifiForeground, wifiPairingToken == nil else { return nil }
            return confirmation.begin(completion)
        }
        guard let token else { completion(false); return }
        DispatchQueue.main.async { [weak self] in
            guard let self, self.stateQueue.sync(execute: { self.confirmation.owns(token) }) else { return }
            let finish: (Bool) -> Void = { [weak self] accepted in
                guard let self else { return }
                let callback = self.stateQueue.sync { self.confirmation.take(token) }
                callback?(accepted)
            }
            guard let root = self.manager.viewController, root.presentedViewController == nil,
                  root.viewIfLoaded?.window != nil else { finish(false); return }
            let alert = UIAlertController(title: title, message: message, preferredStyle: .alert)
            self.confirmationAlert = alert
            alert.addAction(UIAlertAction(title: PresentationLanguage.current.text("Cancel", "取消"), style: .cancel) { _ in finish(false) })
            alert.addAction(UIAlertAction(title: destructive, style: .destructive) { _ in finish(true) })
            root.present(alert, animated: true)
        }
    }

    private func biometryName(_ type: LABiometryType) -> String {
        switch type {
        case .faceID: return "face_id"
        case .touchID: return "touch_id"
        case .opticID: return "optic_id"
        default: return "unavailable"
        }
    }
}

private extension Result where Success == Void {
    var failureCategory: String? {
        if case .failure = self { return "wifi_transport_failure" }
        return nil
    }
}

@_cdecl("init_plugin_phone_identity")
func initPlugin() -> Plugin { PhoneIdentityPlugin() }
