// Host-only doubles. Keep old button references callable after dismissal.
@file:Suppress("UNUSED_PARAMETER")
import java.util.Locale

// PRODUCTION_PROMPTS

private annotation class Command
private data class JSObject(val completed: Boolean, val state: String, val error: String?)
private class RevokePairingArgs(val handle: String) {
    fun getString(key: String) = handle
}
private class Invoke {
    val results = mutableListOf<JSObject>()
    fun resolve(result: JSObject) { results.add(result) }
    fun parseArgs(type: Class<RevokePairingArgs>) = RevokePairingArgs("first")
}

private class Activity {
    lateinit var dialog: AlertDialog
    fun runOnUiThread(action: () -> Unit) = action()
    fun presentationLanguage() = PresentationLanguage.ENGLISH
}

private class AlertDialog {
    companion object { const val BUTTON_POSITIVE = 1 }
    lateinit var cancel: (Any?, Int) -> Unit
    lateinit var click: () -> Unit
    private lateinit var onShow: () -> Unit
    private var onDismiss: (() -> Unit)? = null
    class Builder(activity: Activity) {
        val dialog = AlertDialog().also { activity.dialog = it }
        fun setTitle(value: String) = this
        fun setMessage(value: String) = this
        fun setPositiveButton(value: String, listener: Nothing?) = this
        fun setNegativeButton(value: String, listener: (Any?, Int) -> Unit) = apply { dialog.cancel = listener }
        fun create() = dialog
    }
    fun setOnShowListener(fn: () -> Unit) { onShow = fn }
    fun setOnDismissListener(fn: (() -> Unit)?) { onDismiss = fn }
    fun getButton(which: Int) = this
    fun setOnClickListener(fn: () -> Unit) { click = fn }
    fun show() = onShow()
    fun dismiss() { onDismiss?.invoke() }
}

private class Status {
    var state = "ready"
    var recipient: String? = "original"
    var handles: List<String>? = listOf("first", "control")
    fun optString(key: String) = state
    fun opt(key: String) = recipient
    fun optJSONArray(key: String) = handles?.let { this }
    fun length() = handles!!.size
    fun getJSONObject(index: Int) = RevokePairingArgs(handles!![index])
}

private class PhoneIdentityKeyStore {
    class KeyStoreException(val category: String) : Exception()
    val public get() = this
    val identityId = "identity"
    fun open() = this
    var deletes = 0
    fun deleteIdentity() { deletes++ }
}
private object PairingStateStore {
    enum class Category { MISSING }
    class PairingStateException(val category: Category) : Exception()
    class Pairing(val handle: String, val desktopLabel: String = "same label",
                  val transcriptFingerprint: String = "fixture", val deletionPending: Boolean = false)
    val revoked = mutableListOf<String>()
    fun list(activity: Activity, id: String) = listOf(Pairing("control"), Pairing("first"))
    fun revoke(activity: Activity, id: String, handle: String) { revoked.add(handle) }
}

private class Host {
    val activity = Activity()
    val status = Status()
    val productionIdentity = PhoneIdentityKeyStore()
    val feedback = mutableListOf<String>()
    val stateLock = Any()
    var wifiForeground = true
    private var activeLifecycle: PendingLifecycle? = null
    fun identityStatusReport() = status
    fun displayHint(label: String) = label
    fun lifecycleReport(completed: Boolean, state: String, error: String?) = JSObject(completed, state, error)
    fun keyStoreCategory(value: String) = value
    fun pairingCategory(value: PairingStateStore.Category) = value.name
    fun nativeOperationActive() = activeLifecycle != null
    fun preemptPassiveWifiForLocalOperation() = true
    fun scheduleWifiAutoEvaluation(delay: Int) {}
    fun background() { wifiForeground = false; cancelLifecycle() }

    // PRODUCTION_CALLBACKS
}

fun main() {
    val host = Host()
    for (action in listOf(host::deleteIdentity, host::revokePairing)) {
        val cancelled = Invoke().also(action)
        val old = host.activity.dialog
        old.cancel(null, 0)
        old.dismiss()
        check(cancelled.results.single().error == "user_cancelled")
        val interrupted = Invoke().also(action)
        val previous = host.activity.dialog
        host.background()
        check(interrupted.results.single().error == "lifecycle_cancelled")
        host.wifiForeground = true
        val retry = Invoke().also(action)
        old.click()
        previous.click()
        check(retry.results.isEmpty())
        host.activity.dialog.dismiss()
        check(retry.results.single().error == "user_cancelled")
    }
    for (change in listOf<() -> Unit>(
        { host.status.recipient = "replacement" },
        { host.status.handles = listOf("other", "control") },
        { host.status.handles = null },
    )) {
        val request = Invoke().also(host::deleteIdentity)
        change()
        host.activity.dialog.click()
        check(request.results.single().error == "identity_unavailable")
    }
    check(host.productionIdentity.deletes == 0 && PairingStateStore.revoked.isEmpty())
    val pending = Host()
    pending.status.apply {
        state = "deletion_pending"
        recipient = null
        handles = null
    }
    val cancelCleanup = Invoke().also(pending::deleteIdentity)
    pending.activity.dialog.cancel(null, 0)
    check(cancelCleanup.results.single() == JSObject(false, "deletion_pending", "user_cancelled"))
    val interruptCleanup = Invoke().also(pending::deleteIdentity)
    val staleCleanup = pending.activity.dialog
    pending.background()
    check(interruptCleanup.results.single() == JSObject(false, "deletion_pending", "lifecycle_cancelled"))
    pending.wifiForeground = true
    staleCleanup.click()
    check(pending.productionIdentity.deletes == 0)
    val fresh = Host()
    for (action in listOf(fresh::revokePairing, fresh::deleteIdentity)) {
        val request = Invoke().also(action)
        repeat(2) { fresh.activity.dialog.click() }
        check(request.results.single().completed)
    }
    check(PairingStateStore.revoked == listOf("first") && fresh.productionIdentity.deletes == 1)
    println("PASS: cancel, dismissal, background, stale callbacks, target changes, pending cleanup, single commit")
}
