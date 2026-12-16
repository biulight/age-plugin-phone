// Compile with crates/platform-storage/native/Preview.swift on a logged-in Mac.
// Inject events only into this test process. No camera, protocol data or screenshots.
import AppKit

@main @MainActor
struct PreviewTests {
    static func check(_ ok: Bool, line: Int = #line) {
        if !ok { print("AppKit check failed at line \(line)"); exit(1) }
    }

    static func pump(_ seconds: TimeInterval) {
        let end = ProcessInfo.processInfo.systemUptime + seconds
        repeat {
            check(previewPoll() == 0)
            Thread.sleep(forTimeInterval: 0.016)
        } while ProcessInfo.processInfo.systemUptime < end
    }

    static func mouse(_ type: NSEvent.EventType, in window: NSWindow, at point: NSPoint) {
        let event = NSEvent.mouseEvent(with: type, location: point, modifierFlags: [],
            timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
            context: nil, eventNumber: 0, clickCount: 1, pressure: 1)!
        NSApp.postEvent(event, atStart: false)
    }

    static func click(_ button: NSButton) {
        let window = button.window!
        let point = button.convert(NSPoint(x: button.bounds.midX, y: button.bounds.midY), to: nil)
        mouse(.leftMouseDown, in: window, at: point)
        mouse(.leftMouseUp, in: window, at: point)
    }

    static func key(_ code: UInt16, _ characters: String, in panel: NSWindow) {
        let event = NSEvent.keyEvent(with: .keyDown, location: .zero, modifierFlags: [],
            timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: panel.windowNumber,
            context: nil, characters: characters, charactersIgnoringModifiers: characters,
            isARepeat: false, keyCode: code)!
        NSApp.postEvent(event, atStart: false)
    }

    static func expect(_ action: Int32) {
        for _ in 0..<12 {
            if previewPoll() == action { return }
            Thread.sleep(forTimeInterval: 0.01)
        }
        print("Missing preview event \(action)"); exit(1)
    }

    // Move the test panel, never the user's pointer.
    static func waitForFade(_ panel: NSWindow) {
        let work = panel.screen!.visibleFrame
        let x = NSEvent.mouseLocation.x < work.midX ? work.maxX - panel.frame.width : work.minX
        let y = NSEvent.mouseLocation.y < work.midY ? work.maxY - panel.frame.height : work.minY
        panel.setFrameOrigin(NSPoint(x: x, y: y))
        pump(2.35)
        check(!panel.frame.contains(NSEvent.mouseLocation))
    }

    static func checkPointerControls() {
        check(previewOpen("Mouse test", "Scanning", "Hide", "Cancel") == 1)
        defer { previewClose() }
        let panel = NSApp.windows.first { $0.title == "Mouse test" && $0.isVisible }!
        let buttons = panel.contentView!.subviews.compactMap { $0 as? NSButton }
            .sorted { $0.frame.minX < $1.frame.minX }
        check(buttons.count == 2)
        pump(0.25)
        check(buttons.allSatisfy { $0.alphaValue == 1 && !$0.isHidden })
        let origin = panel.frame.origin
        let start = NSPoint(x: 140, y: 120)
        let end = NSPoint(x: 120, y: 120)
        mouse(.leftMouseDown, in: panel, at: start)
        mouse(.leftMouseDragged, in: panel, at: end)
        mouse(.leftMouseUp, in: panel, at: end)
        pump(0.06)
        check(panel.isKeyWindow && panel.frame.origin.x < origin.x)
        waitForFade(panel)
        check(buttons.allSatisfy { $0.alphaValue == 0 && $0.isHidden })
        // A click can be queued before the next hover update.
        click(buttons[1])
        check(previewPoll() == 0)
        click(buttons[0])
        check(previewPoll() == 0)

        // Deliver Tab to this test window even if another app gained focus.
        panel.makeKey()
        check(panel.isKeyWindow)
        key(48, "\t", in: panel)
        pump(0.15)
        check(buttons.allSatisfy { $0.alphaValue == 1 && !$0.isHidden })
        if panel.firstResponder is NSButton {
            waitForFade(panel)
            check(buttons.allSatisfy { $0.alphaValue == 1 })
        }
        click(buttons[0])
        expect(1)
        previewCollapse(1, "Show")
        pump(0.06)
        click(buttons[0])
        expect(1)
        previewCollapse(0, "Hide")
        waitForFade(panel)
        check(buttons.allSatisfy { $0.alphaValue == 0 && $0.isHidden })
    }

    static func onScreen(_ id: CGWindowID) -> Bool {
        let records = CGWindowListCopyWindowInfo(.optionIncludingWindow, id) as? [[String: Any]]
        return records?.first?[kCGWindowIsOnscreen as String] as? Bool == true
    }

    static func checkCompletion(compact: Bool) {
        check(previewOpen("Completion", "Scanning", "Hide", "Cancel") == 1)
        let panel = NSApp.windows.first { $0.title == "Completion" && $0.isVisible }!
        let id = CGWindowID(panel.windowNumber)
        if compact { previewCollapse(1, "Show") }
        pump(0.3)
        check(onScreen(id))
        let pixels = [UInt32](repeating: 0x00202430, count: 448 * 252)
        pixels.withUnsafeBytes {
            previewDraw($0.baseAddress!, 0, 0, "Response collected", 3, 3, 1)
        }
        previewClose()
        // Pairing may block on stdin here. Do not service another AppKit event.
        check(!panel.isVisible && !onScreen(id))
    }

    static func main() {
        checkCompletion(compact: false)
        checkCompletion(compact: true)
        checkPointerControls()
        for escape in [true, false] {
            check(previewOpen("Test", "Scanning", "Hide", "Cancel") == 1)
            defer { previewClose() }
            check(previewOpen("Other", "Scanning", "Hide", "Cancel") == 0)
            let panel = NSApp.windows.first { $0.title == "Test" && $0.isVisible }!
            let buttons = panel.contentView!.subviews.compactMap { $0 as? NSButton }
                .sorted { $0.frame.minX < $1.frame.minX }
            check(buttons.count == 2 && NSApp.activationPolicy() == .accessory)
            let pixels = [UInt32](repeating: 0x00202430, count: 448*252)
            pixels.withUnsafeBytes {
                previewDraw($0.baseAddress!, pixels.count, 168, "1 / 3", 1, 3, 0)
            }
            pump(0.3)
            check(panel.isVisible && !panel.isKeyWindow && panel.alphaValue > 0.95)
            check(panel.frame.size == NSSize(width: 448, height: 252))
            click(buttons[0])
            expect(1)
            previewCollapse(1, "Show")
            let work = panel.screen!.visibleFrame
            panel.setFrameOrigin(work.origin)
            check(panel.frame.height == 52)
            pixels.withUnsafeBytes {
                previewDraw($0.baseAddress!, 0, 0, "2 / 3", 2, 3, 0)
            }
            pump(0.08)
            click(buttons[0])
            expect(1)
            previewCollapse(0, "Hide")
            pump(0.08)
            check(panel.frame.height == 252 && work.contains(panel.frame))
            if escape {
                check(panel.isKeyWindow)
                key(53, "\u{1b}", in: panel)
            } else {
                click(buttons[1])
            }
            expect(2)
        }
        check(!NSApp.windows.contains { $0.title == "Test" && $0.isVisible })
        print("AppKit preview checks passed")
    }
}
