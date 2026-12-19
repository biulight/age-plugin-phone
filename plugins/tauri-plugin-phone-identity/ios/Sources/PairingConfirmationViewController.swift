import CoreImage
import PhoneIdentityCore
import UIKit

/// Only a native button can commit a pairing. The caller owns the verified
/// transcript and must still check that it owns the foreground operation.
final class PairingConfirmationViewController: UIViewController {
    private let content: PairingViews
    private var session: PairingPresentation
    private var completion: ((PairingPresentation.Result) -> Void)?
    private var symbols: [UIImage]
    private var index = 0
    private var seconds = -1
    private var timer: Timer?

    init?(dark: Bool, label: String, fingerprint: String, frames: [String]?,
          completion: @escaping (PairingPresentation.Result) -> Void) {
        if let frames {
            guard let images = Self.encode(frames) else { return nil }
            symbols = images
        } else {
            symbols = []
        }
        guard let presentation = PairingPresentation(fingerprint: fingerprint) else { return nil }
        session = presentation
        self.completion = completion
        content = PairingViews(dark: dark, qr: frames != nil, name: displayHint(label), grouped: presentation.grouped)
        super.init(nibName: nil, bundle: nil)
        overrideUserInterfaceStyle = dark ? .dark : .light
        modalPresentationStyle = frames == nil ? .overFullScreen : .fullScreen
        modalTransitionStyle = .crossDissolve
        isModalInPresentation = true
    }

    required init?(coder: NSCoder) { nil }
    override func loadView() { view = content }

    override func viewDidLoad() {
        super.viewDidLoad()
        content.confirm.addTarget(self, action: #selector(confirm), for: .touchUpInside)
        content.cancel.addTarget(self, action: #selector(cancel), for: .touchUpInside)
        content.back.addTarget(self, action: #selector(cancel), for: .touchUpInside)
        content.image.image = symbols.first
        content.updateCountdown(session.remaining())
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        guard completion != nil else {
            // A full-screen cover can disappear after it interrupted this session.
            // Let UIKit finish the transition before closing only this stale page.
            DispatchQueue.main.async { [weak self] in self?.dismissIfPresented() }
            return
        }
        guard timer == nil else { return }
        guard session.remaining() > 0 else { finish(.expired); return }
        let timer = Timer(timeInterval: symbols.count > 1 ? 0.35 : 1, repeats: true) { [weak self] _ in
            self?.tick()
        }
        self.timer = timer
        RunLoop.main.add(timer, forMode: .common)
    }

    override func viewDidDisappear(_ animated: Bool) {
        super.viewDidDisappear(animated)
        finish(.interrupted, dismiss: false)
    }

    private static func encode(_ frames: [String]) -> [UIImage]? {
        guard !frames.isEmpty else { return nil }
        let context = CIContext()
        var images: [UIImage] = []
        for frame in frames {
            guard let filter = CIFilter(name: "CIQRCodeGenerator") else { return nil }
            filter.setValue(Data(frame.utf8), forKey: "inputMessage")
            filter.setValue("L", forKey: "inputCorrectionLevel")
            guard let symbol = filter.outputImage else { return nil }
            let image = QRResponseImage.withQuietZone(symbol)
            guard let cg = context.createCGImage(image, from: image.extent) else { return nil }
            images.append(UIImage(cgImage: cg))
        }
        return images
    }

    private func tick() {
        let remaining = session.remaining()
        guard remaining > 0 else { finish(.expired); return }
        if seconds != remaining {
            seconds = remaining
            content.updateCountdown(remaining)
        }
        if symbols.count > 1 {
            index = (index + 1) % symbols.count
            content.image.image = symbols[index]
        }
    }

    @objc private func cancel() { finish(.cancelled) }
    func interrupt() { finish(.interrupted) }

    @objc private func confirm() {
        guard viewIfLoaded?.window?.windowScene?.activationState == .foregroundActive,
              !isBeingDismissed else { finish(.interrupted); return }
        if !symbols.isEmpty && content.image.image == nil { finish(.qrFailure); return }
        finish(.confirmed)
    }

    private func finish(_ action: PairingPresentation.Result, dismiss: Bool = true) {
        guard let callback = completion,
              let result = session.finish(action, displayed: content.fingerprint.text) else { return }
        completion = nil
        timer?.invalidate()
        timer = nil
        content.image.image = nil
        symbols.removeAll()
        if dismiss { dismissIfPresented() }
        callback(result)
    }

    private func dismissIfPresented() {
        guard presentingViewController?.presentedViewController === self,
              presentedViewController == nil, !isBeingDismissed else { return }
        dismiss(animated: false)
    }
}
