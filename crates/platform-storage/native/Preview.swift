import AppKit

// The CLI owns its main thread. Only pump events while it is waiting for a QR response.
@MainActor private var current: PreviewPanel?
private let width: CGFloat = 448
private let height: CGFloat = 252
private let compactHeight: CGFloat = 52
private let mint = NSColor(srgbRed: 0.23, green: 0.95, blue: 0.86, alpha: 1)
private let background = NSColor(srgbRed: 0.045, green: 0.065, blue: 0.09, alpha: 1)

// Avoid a nested tracking loop while the mouse is held. The scanner deadline
// and cancellation must still be checked by the outer Rust loop.
private final class Control: NSButton {
    override func mouseDown(with event: NSEvent) { isHighlighted = true }
    override func mouseDragged(with event: NSEvent) { isHighlighted = contains(event) }
    override func mouseUp(with event: NSEvent) {
        isHighlighted = false
        if contains(event) { _ = sendAction(action, to: target) }
    }
    private func contains(_ event: NSEvent) -> Bool {
        bounds.contains(convert(event.locationInWindow, from: nil))
    }
}

private final class PreviewPanel: NSPanel {
    let video = VideoView()
    let toggle = Control()
    let cancel = Control()
    private var interacted = false
    private var keyboardNavigation = false
    private var lastActive = ProcessInfo.processInfo.systemUptime
    private var pendingToggle = false
    private var cancelled = false
    override var canBecomeKey: Bool { interacted }
    override var canBecomeMain: Bool { false }

    init(work: NSRect, title: String, hint: String, hide: String, cancelLabel: String) {
        let frame = NSRect(x: max(work.minX, work.maxX - width - 16),
                           y: max(work.minY, work.maxY - height - 16), width: width, height: height)
        super.init(contentRect: frame, styleMask: [.borderless, .nonactivatingPanel],
                   backing: .buffered, defer: false)
        self.title = title
        isReleasedWhenClosed = false
        isRestorable = false
        hidesOnDeactivate = false
        isFloatingPanel = true
        level = .floating
        backgroundColor = .clear
        isOpaque = false
        hasShadow = true
        contentView = video
        video.wantsLayer = true
        video.layer?.cornerRadius = 16
        video.layer?.masksToBounds = true
        video.status = hint
        for (i, button) in [toggle, cancel].enumerated() {
            button.frame = NSRect(x: 364 + 40 * i, y: 8, width: 36, height: 36)
            button.isBordered = false
            button.title = ""
            button.imagePosition = .imageOnly
            button.contentTintColor = .white
            button.target = self
            button.action = i == 0 ? #selector(togglePressed) : #selector(cancelPressed)
            button.setAccessibilityLabel(i == 0 ? hide : cancelLabel)
            button.image = NSImage(systemSymbolName: i == 0 ? "eye.slash" : "xmark",
                                   accessibilityDescription: i == 0 ? hide : cancelLabel)
            video.addSubview(button)
        }
        alphaValue = 0
        orderFrontRegardless()
        NSAnimationContext.runAnimationGroup { context in
            context.duration = 0.15
            animator().alphaValue = 1
        }
    }

    @objc private func togglePressed() { pendingToggle.toggle() }
    @objc private func cancelPressed() { cancelled = true }
    override func cancelOperation(_ sender: Any?) { cancelled = true }
    override func performClose(_ sender: Any?) { cancelled = true }

    override func sendEvent(_ event: NSEvent) {
        if event.type == .leftMouseDown {
            // AppKit can focus a button automatically when a drag makes us key.
            keyboardNavigation = false
            if !isKeyWindow {
                interacted = true
                makeKey()
            }
        }
        super.sendEvent(event)
    }

    func collapse(_ hidden: Bool, label: String) {
        video.image = nil
        video.compact = hidden
        toggle.setAccessibilityLabel(label)
        toggle.image = NSImage(systemSymbolName: hidden ? "eye" : "eye.slash", accessibilityDescription: label)
        let h = hidden ? compactHeight : height
        var next = NSRect(x: frame.minX, y: frame.maxY - h, width: width, height: h)
        if let work = screen?.visibleFrame {
            next.origin.x = max(work.minX, min(next.minX, work.maxX - width))
            next.origin.y = max(work.minY, min(next.minY, work.maxY - h))
        }
        setFrame(next, display: true)
        video.needsDisplay = true
    }

    private func setOverlay(_ alpha: CGFloat) {
        guard alpha != video.overlay else { return }
        video.overlay = alpha
        for button in [toggle, cancel] {
            // Transparent NSButtons can still receive clicks.
            button.isHidden = alpha == 0
            button.alphaValue = alpha
        }
        video.needsDisplay = true
    }

    func poll() -> Int32 {
        // No global event monitors. A terminal keeps focus until the user clicks us.
        for _ in 0..<32 {
            guard let e = NSApp.nextEvent(matching: .any, until: .distantPast,
                                          inMode: .default, dequeue: true) else { break }
            if e.type == .keyDown && e.window === self && isKeyWindow {
                if e.keyCode == 53 { cancelled = true; break }
                // Reveal the buttons before AppKit resolves Tab or Shift-Tab.
                if e.keyCode == 48 {
                    keyboardNavigation = true
                    lastActive = ProcessInfo.processInfo.systemUptime
                    setOverlay(1)
                }
            }
            NSApp.sendEvent(e)
            if cancelled { break }
        }
        let now = ProcessInfo.processInfo.systemUptime
        if frame.contains(NSEvent.mouseLocation) || video.compact ||
            (keyboardNavigation && isKeyWindow && firstResponder is NSButton) {
            lastActive = now
        }
        let alpha = CGFloat(max(0, min(1, (2.15 - (now - lastActive)) / 0.15)))
        setOverlay(alpha)
        NSApp.updateWindows()
        if cancelled { return 2 }
        if pendingToggle { pendingToggle = false; return 1 }
        return 0
    }
}

private final class VideoView: NSView {
    var image: CGImage?
    var side: CGFloat = 168
    var status = ""
    var received: UInt8 = 0
    var total: UInt8 = 0
    var complete = false
    var compact = false
    var overlay: CGFloat = 1
    private var drag: NSPoint?
    override var isFlipped: Bool { true }
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    override func mouseDown(with event: NSEvent) { drag = event.locationInWindow }
    override func mouseUp(with event: NSEvent) { drag = nil }
    override func mouseDragged(with event: NSEvent) {
        guard let drag, let window else { return }
        let mouse = window.convertPoint(toScreen: event.locationInWindow)
        window.setFrameOrigin(NSPoint(x: mouse.x - drag.x, y: mouse.y - drag.y))
    }

    override func draw(_ dirtyRect: NSRect) {
        background.setFill()
        bounds.fill()
        if !compact {
            if let image, let context = NSGraphicsContext.current?.cgContext {
                context.saveGState()
                context.translateBy(x: 0, y: bounds.height)
                context.scaleBy(x: 1, y: -1)
                context.interpolationQuality = .none
                context.draw(image, in: bounds)
                context.restoreGState()
            }
            drawGuide()
        }
        if overlay > 0 { drawHeader() }
        drawProgress()
    }

    private func drawGuide() {
        let box = NSRect(x: bounds.midX - side/2, y: bounds.midY - side/2, width: side, height: side)
        let outline = NSBezierPath(roundedRect: box, xRadius: 11, yRadius: 11)
        let length = min(26, side * 0.16)
        for x in [box.minX - 3, box.maxX - length] {
            for y in [box.minY - 3, box.maxY - length] {
                NSGraphicsContext.saveGraphicsState()
                NSBezierPath(rect: NSRect(x: x, y: y, width: length+3, height: length+3)).addClip()
                background.withAlphaComponent(0.52).setStroke()
                outline.lineWidth = 5
                outline.stroke()
                mint.setStroke()
                outline.lineWidth = 3
                outline.stroke()
                NSGraphicsContext.restoreGraphicsState()
            }
        }
    }

    private func drawHeader() {
        if !compact {
            NSGradient(starting: background.withAlphaComponent(0.84 * overlay),
                       ending: background.withAlphaComponent(0))?.draw(
                from: .zero, to: NSPoint(x: 0, y: 80), options: [])
        }
        // The mobile Aurora Key silhouette at 24 points.
        func p(_ x: CGFloat, _ y: CGFloat) -> NSPoint { NSPoint(x: 18+(x-41)*0.06, y: 14+y*0.06) }
        let mark = NSBezierPath()
        mark.move(to: p(66,194))
        mark.curve(to: p(229,5), controlPoint1: p(4,110), controlPoint2: p(104,8))
        mark.curve(to: p(338,105), controlPoint1: p(299,3), controlPoint2: p(340,43))
        mark.curve(to: p(205,257), controlPoint1: p(336,166), controlPoint2: p(282,214))
        for point in [p(202,259),p(202,325),p(251,325),p(251,370),p(202,370),p(202,403),p(130,403),p(130,286)] {
            mark.line(to: point)
        }
        mark.curve(to: p(188,198), controlPoint1: p(130,244), controlPoint2: p(147,225))
        mark.curve(to: p(284,100), controlPoint1: p(242,163), controlPoint2: p(284,142))
        mark.curve(to: p(222,61), controlPoint1: p(284,67), controlPoint2: p(255,57))
        mark.curve(to: p(66,194), controlPoint1: p(148,68), controlPoint2: p(36,124))
        mark.close()
        mark.move(to: p(70,198))
        mark.curve(to: p(97,92), controlPoint1: p(37,168), controlPoint2: p(48,128))
        mark.curve(to: p(186,197), controlPoint1: p(74,151), controlPoint2: p(126,164))
        mark.line(to: p(136,235))
        mark.close()
        mint.withAlphaComponent(overlay).setFill()
        mark.fill()
        ("Lumekey" as NSString).draw(at: NSPoint(x: 43,y: 16), withAttributes: [
            .font: NSFont.systemFont(ofSize: 15, weight: .semibold),
            .foregroundColor: NSColor.white.withAlphaComponent(overlay)])
    }

    private func drawProgress() {
        let y = compact ? bounds.midY : bounds.maxY - 21
        let dots = !complete && total > 0 && total <= 6
        let style: [NSAttributedString.Key: Any] = [
            .font: NSFont.monospacedDigitSystemFont(ofSize: 15, weight: .semibold),
            .foregroundColor: NSColor.white]
        let text = status as NSString
        let size = text.size(withAttributes: style)
        let extra = dots ? CGFloat(total) * 11 + 10 : (complete ? 24.0 : 0.0)
        let w = max(112, size.width + extra + 36)
        let pill = NSBezierPath(roundedRect: NSRect(x: bounds.midX-w/2, y: y-15, width: w, height: 30),
                                xRadius: 15, yRadius: 15)
        background.withAlphaComponent(0.85).setFill()
        pill.fill()
        NSColor.white.withAlphaComponent(0.2).setStroke()
        pill.stroke()
        let left = bounds.midX - (size.width + extra)/2
        if complete {
            let check = NSBezierPath()
            check.move(to: NSPoint(x: left,y: y))
            check.line(to: NSPoint(x: left+5,y: y+4))
            check.line(to: NSPoint(x: left+13,y: y-5))
            check.lineWidth = 2.4
            mint.setStroke()
            check.stroke()
        } else if dots {
            for i in 0..<total {
                let x = left + CGFloat(i) * 11
                (i < received ? mint : NSColor.white.withAlphaComponent(0.3)).setFill()
                NSBezierPath(ovalIn: NSRect(x: x, y: y-3.5, width: 7, height: 7)).fill()
            }
        }
        text.draw(at: NSPoint(x: left+extra, y: y-size.height/2), withAttributes: style)
    }
}

@_cdecl("lumekey_preview_chinese")
public func previewChinese() -> Int32 {
    Locale.preferredLanguages.first?.lowercased().split(separator: "-").first == "zh" ? 1 : 0
}

@_cdecl("lumekey_preview_open") @MainActor
public func previewOpen(_ title: UnsafePointer<CChar>, _ hint: UnsafePointer<CChar>,
                        _ hide: UnsafePointer<CChar>, _ cancel: UnsafePointer<CChar>) -> Int32 {
    autoreleasepool {
        guard current == nil, CGSessionCopyCurrentDictionary() != nil else { return 0 }
        let app = NSApplication.shared
        // An existing accessory can return false for a redundant policy change.
        // Leave a host application's running AppKit event loop alone.
        guard !app.isRunning, let work = NSScreen.main?.visibleFrame,
              app.activationPolicy() == .accessory || app.setActivationPolicy(.accessory)
        else { return 0 }
        current = PreviewPanel(work: work, title: String(cString: title), hint: String(cString: hint),
                               hide: String(cString: hide), cancelLabel: String(cString: cancel))
        return 1
    }
}

@_cdecl("lumekey_preview_poll") @MainActor
public func previewPoll() -> Int32 { autoreleasepool { current?.poll() ?? 0 } }

@_cdecl("lumekey_preview_collapse") @MainActor
public func previewCollapse(_ hidden: Int32, _ label: UnsafePointer<CChar>) {
    autoreleasepool { current?.collapse(hidden != 0, label: String(cString: label)) }
}

@_cdecl("lumekey_preview_draw") @MainActor
public func previewDraw(_ pixels: UnsafeRawPointer, _ count: Int, _ side: UInt16,
                        _ status: UnsafePointer<CChar>, _ received: UInt8, _ total: UInt8, _ done: Int32) {
    autoreleasepool {
        guard let v = current?.video else { return }
        let label = String(cString: status)
        if !v.compact && count == Int(width * height) && side >= 16 && CGFloat(side) <= height {
            let bytes = Data(bytes: pixels, count: count * 4)
            guard let provider = CGDataProvider(data: bytes as CFData) else { return }
            v.image = CGImage(width: Int(width), height: Int(height), bitsPerComponent: 8,
                              bitsPerPixel: 32, bytesPerRow: Int(width)*4, space: CGColorSpaceCreateDeviceRGB(),
                              bitmapInfo: CGBitmapInfo(rawValue: CGBitmapInfo.byteOrder32Little.rawValue |
                                CGImageAlphaInfo.noneSkipFirst.rawValue),
                              provider: provider, decode: nil, shouldInterpolate: false, intent: .defaultIntent)
            v.side = CGFloat(side)
        } else if label == v.status && done == 0 { return }
        v.status = label
        v.setAccessibilityLabel(label)
        v.received = received
        v.total = total
        v.complete = done != 0
        v.needsDisplay = true
        if v.complete { v.displayIfNeeded() }
    }
}

@_cdecl("lumekey_preview_close") @MainActor
public func previewClose() {
    autoreleasepool {
        current?.orderOut(nil)
        current?.video.image = nil
        current?.close()
        current = nil
        // The CLI stops pumping AppKit before it waits for pairing confirmation.
        // Commit the removal now so the last frame cannot linger on screen.
        CATransaction.flush()
    }
}
