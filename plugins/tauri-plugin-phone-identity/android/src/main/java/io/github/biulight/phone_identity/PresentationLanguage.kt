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
