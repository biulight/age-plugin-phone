package io.github.biulight.phone_identity

import android.content.Context
import app.tauri.annotation.InvokeArg
import java.util.Locale

@InvokeArg
class PresentationLanguageArgs {
    var preference: String? = null
}

internal enum class PresentationLanguage(val tag: String) {
    ENGLISH("en"),
    SIMPLIFIED_CHINESE("zh-CN");

    fun text(en: String, zh: String): String = if (this == SIMPLIFIED_CHINESE) zh else en

    companion object {
        fun resolve(preference: String, system: Locale): PresentationLanguage {
            if (preference == "zh-CN") return SIMPLIFIED_CHINESE
            if (preference != "system" || system.language != "zh") return ENGLISH
            return when (system.script) {
                "Hans" -> SIMPLIFIED_CHINESE
                "" -> if (system.country in setOf("HK", "MO", "TW")) ENGLISH else SIMPLIFIED_CHINESE
                else -> ENGLISH
            }
        }
    }
}

private const val KEY = "language"

internal data class IdentityDeletionTarget(val state: String, val recipient: String?, val handles: List<String>?)
internal class IdentityDeletionPrompt(val title: String, val message: String, val action: String)

internal fun PresentationLanguage.deletionPrompt(target: IdentityDeletionTarget): IdentityDeletionPrompt? {
    val (state, recipient, handles) = target
    if (state == "deletion_pending") {
        return IdentityDeletionPrompt(
            text("Finish identity deletion?", "完成身份删除？"),
            text("Deletion has already started. Finish removing remaining keys and pairings. Encrypted files will remain.",
                "删除已开始。继续清理剩余密钥和配对，密文仍会保留。"),
            text("Finish cleanup", "完成清理"),
        )
    }
    if (state != "ready" || recipient.isNullOrBlank() || handles == null) return null
    val pairingCount = handles.size
    return IdentityDeletionPrompt(
        text("Delete phone identity?", "删除手机身份？"),
        text("Public recipient", "公开收件人") + "\n$recipient\n\n" +
            text("Pairings affected: $pairingCount", "受影响的配对数：$pairingCount") + "\n\n" +
            text("This permanently deletes the StrongBox identity and revokes all pairings. Encrypted files remain. " +
                "Confirm only if you have verified independent recovery.",
                "这将永久删除 StrongBox 身份并撤销全部配对。密文仍会保留。仅在已验证独立恢复方式可用后确认。"),
        text("I verified recovery. Delete", "已验证恢复，删除身份"),
    )
}

internal fun Context.languagePreference(update: String? = null): String {
    val prefs = getSharedPreferences("phone-presentation", Context.MODE_PRIVATE)
    if (update != null) {
        require(update in setOf("system", "en", "zh-CN"))
        prefs.edit().putString(KEY, update).apply()
    }
    return when (val saved = prefs.getString(KEY, null)) {
        "zh-CN", "en" -> saved
        else -> "system"
    }
}

internal fun Context.presentationLanguage(preference: String = languagePreference()): PresentationLanguage =
    PresentationLanguage.resolve(preference, resources.configuration.locales[0])
