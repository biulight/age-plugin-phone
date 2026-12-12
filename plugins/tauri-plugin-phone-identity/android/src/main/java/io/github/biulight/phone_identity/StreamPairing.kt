package io.github.biulight.phone_identity

/**
 * Only the waiting stream is cancellable by the WebView. The native confirmation
 * controller owns the verified transcript after handoff. Keep the operation slot
 * until its worker has stopped using the shared confirmation coordinator.
 */
internal class StreamPairing(val wifi: Boolean, private val attemptId: String?) {
    private val resources = mutableListOf<AutoCloseable>()
    private var terminal = false
    var cancellation: String? = null
        private set

    @Synchronized
    fun <T : AutoCloseable> own(resource: T): T {
        if (terminal) {
            resource.close()
            throw StreamTransportException()
        }
        resources.add(resource)
        return resource
    }

    @Synchronized
    fun cancelFromUi(id: String?): Boolean {
        if (id.isNullOrBlank() || id != attemptId) return false
        return cancel("user_cancelled")
    }

    @Synchronized
    fun cancel(reason: String): Boolean {
        if (terminal) return false
        cancellation = reason
        finish()
        return true
    }

    @Synchronized
    fun finish(): Boolean {
        if (terminal) return false
        terminal = true
        resources.forEach { it.close() }
        resources.clear()
        return true
    }
}
