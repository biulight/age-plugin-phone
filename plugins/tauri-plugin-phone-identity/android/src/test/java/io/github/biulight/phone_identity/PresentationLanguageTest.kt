package io.github.biulight.phone_identity

import com.fasterxml.jackson.databind.ObjectMapper
import java.util.Locale
import org.junit.Assert.assertEquals
import org.junit.Test

class PresentationLanguageTest {
    @Test
    fun deletionRequiresKnownScopeAndAcknowledgementButPendingCleanupIsSeparate() {
        val target = IdentityDeletionTarget("ready", "public-example", listOf("first", "second"))
        for (language in PresentationLanguage.entries) {
            val prompt = checkNotNull(language.deletionPrompt(target))
            check("public-example" in prompt.message && "second" !in prompt.message)
            check(language.text("Pairings affected: 2", "受影响的配对数：2") in prompt.message)
            check(language.text("Encrypted files remain", "密文仍会保留") in prompt.message)
            check(language.text("I verified recovery", "已验证恢复") in prompt.action)
            check(language.deletionPrompt(target.copy(recipient = null)) == null)
            check(language.deletionPrompt(target.copy(handles = null)) == null)
            check(language.deletionPrompt(target.copy(state = "unavailable")) == null)
            val pending = checkNotNull(language.deletionPrompt(IdentityDeletionTarget("deletion_pending", null, null)))
            assertEquals(language.text("Finish cleanup", "完成清理"), pending.action)
            check(language.text("Pairings affected", "受影响的配对数") !in pending.message)
        }
    }

    @Test
    fun explicitPreferencesOverrideSystemAndUnsupportedScriptsUseEnglish() {
        fun resolved(preference: String, tag: String) =
            PresentationLanguage.resolve(preference, Locale.forLanguageTag(tag)).tag
        assertEquals("zh-CN", resolved("system", "zh-Hans-SG"))
        assertEquals("zh-CN", resolved("system", "zh-CN"))
        assertEquals("en", resolved("system", "zh-Hant-CN"))
        assertEquals("en", resolved("system", "zh-TW"))
        assertEquals("en", resolved("system", "fr-FR"))
        assertEquals("en", resolved("en", "zh-CN"))
        assertEquals("zh-CN", resolved("zh-CN", "en-US"))
    }

    @Test
    fun bridgeArgumentsCarryOnlyAPreference() {
        val args = ObjectMapper().readValue("""{"preference":"zh-CN"}""", PresentationLanguageArgs::class.java)
        assertEquals("zh-CN", args.preference)
    }
}
