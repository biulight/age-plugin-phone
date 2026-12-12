import Foundation

/// Owned by the plugin state queue. Call the returned completion outside the queue.
package struct NativeConfirmation {
    private var pending: (token: UUID, completion: (Bool) -> Void)?

    package init() {}

    package mutating func begin(_ completion: @escaping (Bool) -> Void) -> UUID? {
        guard pending == nil else { return nil }
        let token = UUID()
        pending = (token, completion)
        return token
    }

    package func owns(_ token: UUID) -> Bool { pending?.token == token }

    package mutating func take(_ token: UUID) -> ((Bool) -> Void)? {
        guard owns(token) else { return nil }
        defer { pending = nil }
        return pending?.completion
    }

    package mutating func cancel() -> (() -> Void)? {
        guard let current = pending else { return nil }
        pending = nil
        return { current.completion(false) }
    }
}
