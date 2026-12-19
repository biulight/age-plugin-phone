import Foundation

/// Bound to one verified native transcript. Formatting is not a protocol normalization rule.
package struct PairingPresentation {
    package enum Result: Equatable {
        case confirmed, cancelled, expired, mismatch, interrupted, qrFailure
    }

    package let grouped: String
    private let start: TimeInterval
    private var closed = false

    package init?(fingerprint: String, now: TimeInterval = ProcessInfo.processInfo.systemUptime) {
        let bytes = Array(fingerprint.utf8)
        guard bytes.count == 64, bytes.allSatisfy({ (48...57).contains($0) || (97...102).contains($0) }) else { return nil }
        grouped = stride(from: 0, to: 64, by: 16).map { offset in
            stride(from: offset, to: offset + 16, by: 4).map { i in
                String(decoding: bytes[i..<(i + 4)], as: UTF8.self)
            }.joined(separator: " ")
        }.joined(separator: "\n")
        start = now
    }

    package func remaining(now: TimeInterval = ProcessInfo.processInfo.systemUptime) -> Int {
        let elapsed = now - start
        guard !closed, elapsed >= 0, elapsed < 300 else { return 0 }
        return Int(ceil(300 - elapsed))
    }

    // Recheck the actual displayed characters and monotonic time on tap, even if the timer is delayed.
    package mutating func finish(_ action: Result, displayed: String? = nil,
                                 now: TimeInterval = ProcessInfo.processInfo.systemUptime) -> Result? {
        guard !closed else { return nil }
        defer { closed = true }
        guard action == .confirmed else { return action }
        guard remaining(now: now) > 0 else { return .expired }
        guard let displayed, displayed.utf8.elementsEqual(grouped.utf8) else { return .mismatch }
        return .confirmed
    }
}
