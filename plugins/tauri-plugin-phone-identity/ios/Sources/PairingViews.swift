import UIKit

enum PairingTheme: String, Decodable {
    case light, dark
}

private final class AuroraLines: UIView {
    override func draw(_ rect: CGRect) {
        let w = bounds.width, h = bounds.height
        UIColor(red: 0.10, green: 0.81, blue: 0.82, alpha: 0.36).setStroke()
        for i in 0..<24 {
            let n = CGFloat(i) / 23
            let line = UIBezierPath()
            line.lineWidth = 0.6
            line.move(to: CGPoint(x: 0, y: h * (0.46 + n * 0.14)))
            line.addCurve(to: CGPoint(x: w, y: h * (0.32 + n * 0.22)),
                          controlPoint1: CGPoint(x: w * 0.27, y: h * (0.18 + n * 0.8)),
                          controlPoint2: CGPoint(x: w * 0.66, y: h * (0.99 - n * 0.7)))
            line.stroke()
        }
    }
}

private final class GradientButton: UIButton {
    override class var layerClass: AnyClass { CAGradientLayer.self }
    override var isHighlighted: Bool { didSet { alpha = isHighlighted ? 0.72 : 1 } }
}

/// The same native content is embedded in a modal card or a scrolling QR screen.
final class PairingViews: UIView {
    let fingerprint = UILabel()
    let countdown = UILabel()
    let image = UIImageView()
    let cancel = UIButton(type: .system)
    let back = UIButton(type: .system)
    let confirm: UIButton = GradientButton(type: .custom)
    private let language = PresentationLanguage.current
    private let dark: Bool
    private let background = CAGradientLayer()
    private let stack = UIStackView()

    private func color(_ light: Int, _ night: Int) -> UIColor {
        let rgb = dark ? night : light
        return UIColor(red: CGFloat((rgb >> 16) & 255) / 255, green: CGFloat((rgb >> 8) & 255) / 255,
                       blue: CGFloat(rgb & 255) / 255, alpha: 1)
    }
    private var ink: UIColor { color(0x0c1821, 0xf6faff) }
    private var secondary: UIColor { color(0x4d5c6a, 0xadbdcc) }
    private var accent: UIColor { color(0x007e75, 0x5bf4ee) }

    init(dark: Bool, qr: Bool, name: String, grouped: String) {
        self.dark = dark
        super.init(frame: .zero)
        accessibilityViewIsModal = true
        if qr {
            background.colors = [color(0xeaf5ff, 0x09151f), color(0xf9fdff, 0x071016), color(0xeef5ff, 0x0b1822)].map(\.cgColor)
            layer.insertSublayer(background, at: 0)
        } else {
            backgroundColor = UIColor(red: 0.02, green: 0.08, blue: 0.13, alpha: 0.40)
            stack.backgroundColor = color(0xf9fcff, 0x16232f)
            stack.layer.cornerRadius = 24
            stack.layer.borderWidth = 1
            stack.layer.borderColor = color(0xe3ecf6, 0x34414d).cgColor
        }
        layoutContent(qr: qr)
        if qr {
            addQR()
        } else {
            stack.addArrangedSubview(label(language.text("Compare pairing fingerprint", "核对配对指纹"), 22, .bold))
        }
        addDevice(name)
        let instruction = qr
            ? language.text("After scanning, compare all 64 characters", "扫码后，请核对两端完整指纹")
            : language.text("Compare all 64 characters on both devices. Confirm only if they match.",
                            "请逐位核对电脑和手机上的指纹\n全部一致后再确认")
        let prompt = label(instruction, qr ? 16 : 15, qr ? .semibold : .regular)
        prompt.textColor = qr ? ink : secondary
        stack.addArrangedSubview(prompt)
        addFingerprint(grouped)
        addActions()
    }

    required init?(coder: NSCoder) { nil }

    override func layoutSubviews() {
        super.layoutSubviews()
        background.frame = bounds
    }

    private func label(_ text: String, _ size: CGFloat, _ weight: UIFont.Weight) -> UILabel {
        let view = UILabel()
        view.font = UIFontMetrics.default.scaledFont(for: .systemFont(ofSize: size, weight: weight))
        view.adjustsFontForContentSizeCategory = true
        view.textAlignment = .center
        view.textColor = ink
        view.numberOfLines = 0
        view.text = text
        return view
    }

    private func layoutContent(qr: Bool) {
        let scroll = UIScrollView()
        scroll.translatesAutoresizingMaskIntoConstraints = false
        scroll.contentInsetAdjustmentBehavior = .never
        addSubview(scroll)
        stack.translatesAutoresizingMaskIntoConstraints = false
        stack.axis = .vertical
        stack.spacing = qr ? 12 : 15
        stack.isLayoutMarginsRelativeArrangement = true
        stack.insetsLayoutMarginsFromSafeArea = false
        stack.directionalLayoutMargins = .init(top: qr ? 4 : 18, leading: 18, bottom: 10, trailing: 18)
        scroll.addSubview(stack)
        let safe = safeAreaLayoutGuide, content = scroll.contentLayoutGuide, viewport = scroll.frameLayoutGuide
        let fill = content.heightAnchor.constraint(equalTo: viewport.heightAnchor)
        fill.priority = .defaultLow
        let width = stack.widthAnchor.constraint(equalTo: viewport.widthAnchor, constant: qr ? 0 : -28)
        width.priority = .defaultHigh
        NSLayoutConstraint.activate([
            scroll.topAnchor.constraint(equalTo: safe.topAnchor), scroll.bottomAnchor.constraint(equalTo: safe.bottomAnchor),
            scroll.leadingAnchor.constraint(equalTo: safe.leadingAnchor), scroll.trailingAnchor.constraint(equalTo: safe.trailingAnchor),
            content.widthAnchor.constraint(equalTo: viewport.widthAnchor),
            content.heightAnchor.constraint(greaterThanOrEqualTo: viewport.heightAnchor), fill,
            stack.centerXAnchor.constraint(equalTo: content.centerXAnchor),
            stack.centerYAnchor.constraint(equalTo: content.centerYAnchor),
            stack.topAnchor.constraint(greaterThanOrEqualTo: content.topAnchor, constant: 12),
            stack.widthAnchor.constraint(lessThanOrEqualToConstant: qr ? 510 : 410),
            stack.widthAnchor.constraint(lessThanOrEqualTo: viewport.widthAnchor, constant: qr ? 0 : -28), width
        ])
    }

    private func addQR() {
        let header = UIView()
        let title = label(language.text("QR pairing", "二维码配对"), 19, .semibold)
        back.setImage(UIImage(systemName: "arrow.left"), for: .normal)
        back.tintColor = ink
        back.accessibilityLabel = language.text("Cancel pairing", "取消配对")
        for view in [title, back] { view.translatesAutoresizingMaskIntoConstraints = false; header.addSubview(view) }
        stack.addArrangedSubview(header)
        stack.addArrangedSubview(label(language.text("Scan this code with your computer", "请用电脑扫描下方二维码"), 19, .semibold))
        let lines = AuroraLines()
        lines.backgroundColor = .clear
        lines.contentMode = .redraw
        let card = UIView()
        card.backgroundColor = .white
        card.layer.cornerRadius = 16
        card.translatesAutoresizingMaskIntoConstraints = false
        lines.addSubview(card)
        image.translatesAutoresizingMaskIntoConstraints = false
        image.contentMode = .scaleAspectFit
        image.layer.magnificationFilter = .nearest
        image.layer.minificationFilter = .nearest
        card.addSubview(image)
        stack.addArrangedSubview(lines)
        let preferred = card.widthAnchor.constraint(equalToConstant: 264)
        preferred.priority = UILayoutPriority(999)
        NSLayoutConstraint.activate([
            back.leadingAnchor.constraint(equalTo: header.leadingAnchor), back.widthAnchor.constraint(equalToConstant: 44),
            back.topAnchor.constraint(equalTo: header.topAnchor), back.bottomAnchor.constraint(equalTo: header.bottomAnchor),
            back.heightAnchor.constraint(greaterThanOrEqualToConstant: 44),
            title.centerYAnchor.constraint(equalTo: header.centerYAnchor), title.topAnchor.constraint(greaterThanOrEqualTo: header.topAnchor),
            title.leadingAnchor.constraint(equalTo: header.leadingAnchor, constant: 46),
            title.trailingAnchor.constraint(equalTo: header.trailingAnchor, constant: -46),
            card.widthAnchor.constraint(lessThanOrEqualTo: lines.widthAnchor), preferred,
            card.centerXAnchor.constraint(equalTo: lines.centerXAnchor), card.heightAnchor.constraint(equalTo: card.widthAnchor),
            card.topAnchor.constraint(equalTo: lines.topAnchor), card.bottomAnchor.constraint(equalTo: lines.bottomAnchor),
            image.topAnchor.constraint(equalTo: card.topAnchor, constant: 10), image.bottomAnchor.constraint(equalTo: card.bottomAnchor, constant: -10),
            image.leadingAnchor.constraint(equalTo: card.leadingAnchor, constant: 10), image.trailingAnchor.constraint(equalTo: card.trailingAnchor, constant: -10)
        ])
    }

    private func addDevice(_ name: String) {
        let title = label(name.isEmpty ? language.text("Computer", "电脑") : name, 17, .semibold)
        title.numberOfLines = 2
        title.textAlignment = .natural
        let hint = label(language.text("Name is for reference only", "电脑名称仅供参考"), 13, .regular)
        hint.textAlignment = .natural
        hint.textColor = secondary
        let detail = UIStackView(arrangedSubviews: [title, hint])
        detail.axis = .vertical
        let icon = UIImageView(image: UIImage(systemName: "laptopcomputer"))
        icon.preferredSymbolConfiguration = UIImage.SymbolConfiguration(pointSize: 28, weight: .regular)
        icon.contentMode = .scaleAspectFit
        icon.tintColor = accent
        icon.widthAnchor.constraint(equalToConstant: 40).isActive = true
        let row = UIStackView(arrangedSubviews: [icon, detail])
        row.alignment = .center
        row.spacing = 10
        let wrapper = UIStackView(arrangedSubviews: [row])
        wrapper.axis = .vertical
        wrapper.alignment = .center
        stack.addArrangedSubview(wrapper)
    }

    private func addFingerprint(_ grouped: String) {
        fingerprint.text = grouped
        fingerprint.numberOfLines = 0
        fingerprint.textColor = ink
        fingerprint.textAlignment = .center
        fingerprint.semanticContentAttribute = .forceLeftToRight
        fingerprint.font = UIFontMetrics.default.scaledFont(for: .monospacedSystemFont(ofSize: 18, weight: .medium))
        fingerprint.adjustsFontForContentSizeCategory = true
        let panel = UIStackView(arrangedSubviews: [fingerprint])
        panel.axis = .vertical
        panel.isLayoutMarginsRelativeArrangement = true
        panel.directionalLayoutMargins = .init(top: 14, leading: 6, bottom: 14, trailing: 6)
        panel.backgroundColor = color(0xeef5f9, 0x263642)
        panel.layer.cornerRadius = 14
        stack.addArrangedSubview(panel)
    }

    private func addActions() {
        countdown.textAlignment = .center
        countdown.textColor = secondary
        countdown.font = .preferredFont(forTextStyle: .subheadline)
        countdown.adjustsFontForContentSizeCategory = true
        countdown.numberOfLines = 0
        stack.addArrangedSubview(countdown)
        confirm.setTitle(language.text("Fingerprints match · Pair", "指纹一致，确认配对"), for: .normal)
        confirm.setTitleColor(color(0xffffff, 0x042126), for: .normal)
        let gradient = confirm.layer as? CAGradientLayer
        gradient?.colors = [color(0x008775, 0x50f9e3).cgColor, color(0x007c73, 0x48e5fb).cgColor]
        gradient?.startPoint = CGPoint(x: 0, y: 0.3)
        gradient?.endPoint = CGPoint(x: 1, y: 0.7)
        confirm.layer.cornerRadius = 16
        cancel.setTitle(language.text("Cancel pairing", "取消配对"), for: .normal)
        cancel.setTitleColor(accent, for: .normal)
        for button in [confirm, cancel] {
            button.titleLabel?.font = UIFontMetrics.default.scaledFont(for: .systemFont(ofSize: 17, weight: .semibold))
            button.titleLabel?.adjustsFontForContentSizeCategory = true
            button.titleLabel?.numberOfLines = 0
            button.titleLabel?.textAlignment = .center
            button.heightAnchor.constraint(greaterThanOrEqualToConstant: button === confirm ? 53 : 48).isActive = true
            stack.addArrangedSubview(button)
        }
        stack.setCustomSpacing(3, after: confirm)
    }

    func updateCountdown(_ seconds: Int) {
        let line = NSMutableAttributedString()
        if let clock = UIImage(systemName: "clock") {
            let icon = NSTextAttachment()
            icon.image = clock.withTintColor(secondary, renderingMode: .alwaysOriginal)
            line.append(NSAttributedString(attachment: icon))
        }
        line.append(NSAttributedString(string: language.text(" Time left on this phone ", " 本机确认剩余 ") +
            String(format: "%02d:%02d", seconds / 60, seconds % 60)))
        countdown.attributedText = line
    }
}
